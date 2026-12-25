/** What the time line of a replay draws: the server's head, or the same read from the steps where a server sends none. */
import type {
  EventBatch,
  PlayerId,
  ReplayHead,
  ReplayLife,
  ReplayMoment,
  ReplayTurn,
} from '@/protocol/generated'
import { isKnownKind } from './momentWords'

/** The turns, the lives and the moments of a replay. */
export interface Outline {
  /** How many steps the replay has. */
  total: number
  turns: readonly ReplayTurn[]
  life: readonly (readonly ReplayLife[])[]
  moments: readonly ReplayMoment[]
  /** Whether the steps were made later, under today's cards. */
  rebuilt: boolean
  /** Why the replay stops before the game's end. */
  cutShort: string | null
}

/** The outline of `total` steps: from `head`, else from the steps loaded so far, which know no moments. */
export function outlineOf(head: ReplayHead | null, steps: readonly EventBatch[], total: number): Outline {
  if (head !== null) {
    return {
      total,
      turns: head.turns,
      life: head.life,
      moments: head.moments
        .filter((one) => isKnownKind(one.kind) && one.from < total)
        .sort((one, other) => one.to - other.to),
      rebuilt: head.source === 'Rebuilt',
      cutShort: head.cut_short,
    }
  }
  const turns: ReplayTurn[] = []
  const life: ReplayLife[][] = []
  steps.forEach(({ table }, step) => {
    const { number, active } = table.turn
    if (table.stage === 'Turns' && turns.at(-1)?.turn !== number)
      turns.push({ turn: number, seat: active, step })
    table.players.forEach((player, seat) => {
      const line = (life[seat] ??= [])
      if (line.at(-1)?.life !== player.life) line.push({ step, life: player.life })
    })
  })
  return { total, turns, life, moments: [], rebuilt: false, cutShort: null }
}

/** The turn `step` lies in; undefined before the first. */
export function turnAt(turns: readonly ReplayTurn[], step: number): ReplayTurn | undefined {
  return turns.findLast((turn) => turn.step <= step)
}

/** Where a step of a whole turn leads: the next turn's start, or this turn's, or the one before from its start. */
export function turnStep(turns: readonly ReplayTurn[], step: number, by: 1 | -1, last: number): number {
  if (by === 1) return turns.find((turn) => turn.step > step)?.step ?? last
  return turns.findLast((turn) => turn.step < step)?.step ?? 0
}

/** The life of every seat at `step`. */
export function livesAt(life: Outline['life'], step: number): (number | undefined)[] {
  return life.map((line) => (line.findLast((one) => one.step <= step) ?? line[0])?.life)
}

/** One turn as a band of the time line. */
export interface Band {
  turn: number
  seat: PlayerId
  from: number
  /** The step after its last. */
  to: number
}

export function bandsOf({ turns, total }: Pick<Outline, 'turns' | 'total'>): Band[] {
  return turns.map(({ turn, seat, step }, at) => ({
    turn,
    seat,
    from: step,
    to: turns[at + 1]?.step ?? total,
  }))
}

/** How high the life lines reach: the most any seat starts with and a quarter, so one great gain does not flatten the rest. */
export function lifeTop(life: Outline['life']): number {
  const start = Math.max(1, ...life.map((line) => line[0]?.life ?? 0))
  const most = Math.max(start, ...life.flatMap((line) => line.map((one) => one.life)))
  return Math.min(most, Math.ceil(start * 1.25))
}

/** A seat's life as the path of a line `total` wide and 100 high, from its first life to `end`. */
export function lifePath(line: readonly ReplayLife[], top: number, end: number): string {
  const y = (life: number): number => Math.round((1 - Math.max(0, Math.min(top, life)) / top) * 1000) / 10
  const [first, ...rest] = line
  if (first === undefined) return ''
  const steps = rest.map((one) => `H${one.step}V${y(one.life)}`).join('')
  return `M${first.step} ${y(first.life)}${steps}H${end}`
}
