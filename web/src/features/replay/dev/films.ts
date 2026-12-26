/**
 * Recorded bot games for `/dev/replay`: the steps the first seat saw, the result and the moments, as gzip in base64
 * (`cargo run -p mtg-stats --example moments -- film commander 318 <file>`, `film duel 325 <file>`).
 */
import type {
  EventBatch,
  GameResult,
  Replay,
  ReplayHead,
  ReplayMoment,
  ReplayReaction,
} from '@/protocol/generated'
import { outlineOf } from '../outline'
import long from './films/long.txt?raw'
import short from './films/short.txt?raw'

/** A game of four seats and 471 steps, and a duel of 87. */
export type FilmName = 'long' | 'short'

const FILMS: Record<FilmName, { packed: string; names: string[] }> = {
  long: { packed: long, names: ['Ada', 'Bo', 'Cy', 'Dee'] },
  short: { packed: short, names: ['Ada', 'Bo'] },
}

interface Packed {
  result: GameResult | null
  moments: ReplayMoment[]
  steps: EventBatch[]
}

async function unpack(packed: string): Promise<Packed> {
  const bytes = Uint8Array.from(atob(packed.trim()), (char) => char.charCodeAt(0))
  const { body } = new Response(bytes)
  if (body === null) throw new Error('an empty film')
  const stream = body.pipeThrough(new DecompressionStream('gzip'))
  return (await new Response(stream).json()) as Packed
}

export interface Film {
  replay: Replay
  head: ReplayHead
}

/** What the others showed the table as each of `moments` happened. */
const reactionsTo = (moments: readonly ReplayMoment[], names: readonly string[]): ReplayReaction[] =>
  moments.flatMap(({ seat, to }) =>
    names.flatMap((name, at) =>
      at === seat ? [] : [{ step: to, emoji: at % 2 === 0 ? '😱' : '👏', by: { who: { Seat: at }, name } }],
    ),
  )

/** The film `name` as a server sends it. */
export async function loadFilm(name: FilmName): Promise<Film> {
  const { packed, names } = FILMS[name]
  const { result, moments, steps } = await unpack(packed)
  const total = steps.length
  const { turns, life } = outlineOf(null, steps, total)
  return {
    replay: { seat: 0, viewer: 0, names, result, total, first: 0, steps },
    head: {
      seat: 0,
      names,
      result,
      total,
      turns: [...turns],
      life: life.map((line) => [...line]),
      moments,
      reactions: reactionsTo(moments, names),
      source: 'Recorded',
      cut_short: null,
    },
  }
}

/** Where the film of a log that no longer folds ends. */
export const CUT_AT = 340

/** `film` as a server sends the replay of a game whose log folds no further than `CUT_AT` steps. */
export function cutShort({ replay, head }: Film): Film {
  const total = CUT_AT
  return {
    replay: { ...replay, total, steps: replay.steps.slice(0, total) },
    head: {
      ...head,
      total,
      turns: head.turns.filter((turn) => turn.step < total),
      life: head.life.map((line) => line.filter((one) => one.step < total)),
      moments: head.moments.filter((moment) => moment.to < total),
      reactions: (head.reactions ?? []).filter((one) => one.step < total),
      source: 'Rebuilt',
      cut_short:
        'The cards and rules have changed since this game was played, and its record cannot be followed past this point.',
    },
  }
}
