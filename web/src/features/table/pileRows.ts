/** What the pod says of a graveyard and an exile (pure): the cards somebody can use from there first, each with why, then the newest; and how many of them stand whole in the room there is. */
import type { ObjectId, ObjectView, PileGoalView, PlayableView } from '@/protocol/generated'
import { exileGroups } from './exileGroups'
import type { ExileContext, ExileGroup } from './exileGroups'

/** The two piles a pod lists. */
export type PileZone = 'graveyard' | 'exile'

/** One card of a pile as the pod lists it. */
export interface PileRow {
  id: ObjectId
  zone: PileZone
  name: string
  /** The viewer can play or use it from there now. */
  now: boolean
  /** Somebody can use it from there, as every seat can read on it. */
  use: boolean
  /** Why it matters where it lies, in a few words ("Flashback", "Held: Banisher Priest"); empty for a card that only lies there. */
  why: string
  /** The same in a sentence, where there is more to say. */
  words: string
}

/** The keywords that let a card be cast or used from a graveyard, as its text names them. */
const FROM_GRAVEYARD =
  /^(aftermath|disturb|dredge|embalm|encore|escape|eternalize|flashback|harmonize|jump-start|mayhem|recover|retrace|scavenge|unearth)\b/i

/** An ability worded to work from the graveyard its card lies in. */
const OWN_GRAVEYARD = /\b(this card|it) from your graveyard\b/i

type Lying = Pick<ObjectView, 'id'> &
  Partial<Pick<ObjectView, 'name' | 'keywords' | 'activated' | 'counters' | 'playable' | 'types'>>

/** What a card in a graveyard can still do from there by the words every seat reads on it; empty for one that cannot. */
export function graveyardUse(card: Lying): string {
  const keyword = card.keywords?.find((word) => FROM_GRAVEYARD.test(word))
  if (keyword !== undefined) return keyword
  const ability = card.activated?.find(
    ({ cost, effect }) =>
      OWN_GRAVEYARD.test(`${cost}. ${effect}`) ||
      (card.name !== undefined &&
        card.name !== '' &&
        `${cost}. ${effect}`.includes(`${card.name} from your graveyard`)),
  )
  if (ability === undefined) return ''
  return FROM_GRAVEYARD.exec(ability.keyword ?? '')?.[1] ?? `Ability: ${ability.cost.split(',')[0] ?? ''}`
}

/** The cards of a graveyard, those that can be used from there first; one group without a title where none can. */
export function graveyardGroups(cards: readonly Lying[]): ExileGroup[] {
  const usable = cards.filter((card) => graveyardUse(card) !== '')
  const rest = cards.filter((card) => !usable.includes(card))
  const ids = (of: readonly Lying[]): ObjectId[] => of.map((card) => card.id)
  if (usable.length === 0) return [{ key: 'all', title: '', ids: ids(cards) }]
  return [
    { key: 'use', title: 'Can be used from the graveyard', ids: ids(usable) },
    ...(rest.length === 0 ? [] : [{ key: 'rest', title: 'Other cards', ids: ids(rest) }]),
  ]
}

/** The card types among `cards`, which delirium and the like count, by the alphabet. */
export function cardTypesOf(cards: readonly Lying[]): string[] {
  return [...new Set(cards.flatMap((card) => card.types ?? []))].sort()
}

/**
 * How far a graveyard is for the cards that ask for it, as the server counts it: "3 of 4 card types for Patchwork
 * Beastie", and that the number is reached once it is.
 */
export function goalLine(goal: PileGoalView, nameOf: (id: ObjectId) => string): string {
  const names = [...new Set(goal.cards.map(nameOf))]
  const asking =
    names.length > 3 ? `${names.slice(0, 3).join(', ')} and ${names.length - 3} more` : names.join(', ')
  return goal.have < goal.need
    ? `${goal.have} of ${goal.need} ${goal.what} for ${asking}`
    : `${goal.need} ${goal.what} reached for ${asking}`
}

/** The time counters of a suspended card in words; empty for a card without. */
function timeLeft(card: Lying): string {
  const time = card.counters?.find(([kind]) => typeof kind === 'object' && kind.Other === 'time')?.[1] ?? 0
  return time === 0 ? '' : `${time} time ${time === 1 ? 'counter' : 'counters'}`
}

/** Who may play an exiled card, until when: "Play until end of turn", "Bo may play it". */
function playShort(plays: readonly PlayableView[], { name, viewer }: ExileContext): string {
  const mine = plays.find((one) => one.player === viewer)
  if (mine !== undefined) return mine.duration === undefined ? 'You may play it' : `Play ${mine.duration}`
  const [first] = plays
  return first === undefined ? '' : `${name(first.player)} may play it`
}

/**
 * The cards of both piles, oldest first as the view lists them, in the order the pod shows them: what the viewer can
 * play now, what can be used or comes back, then the rest of the graveyard and of the exile, the newest first.
 */
export function pileRows(
  graveyard: readonly ObjectId[],
  exile: readonly ObjectId[],
  objects: Readonly<Record<ObjectId, ObjectView | undefined>>,
  legal: ReadonlySet<ObjectId>,
  at: ExileContext,
): PileRow[] {
  const nameOf = (id: ObjectId): string => objects[id]?.name || 'Face-down card'
  const buried = graveyard.toReversed().map((id): PileRow => {
    const why = graveyardUse(objects[id] ?? { id })
    return { id, zone: 'graveyard', name: nameOf(id), now: legal.has(id), use: why !== '', why, words: why }
  })
  const cards = exile.toReversed().map((id): Lying => objects[id] ?? { id })
  const titles = new Map(exileGroups(cards, at).flatMap(({ ids, title }) => ids.map((id) => [id, title])))
  const exiled = cards.map((card): PileRow => {
    const title = titles.get(card.id) ?? ''
    const plays = card.playable ?? []
    const held = at.holder(card.id)
    const why =
      plays.length > 0
        ? playShort(plays, at)
        : held !== undefined
          ? `Held: ${held.name === '' ? 'face-down card' : held.name}`
          : timeLeft(card)
    return {
      id: card.id,
      zone: 'exile',
      name: nameOf(card.id),
      now: legal.has(card.id),
      use: plays.length > 0,
      why,
      words: title === '' || title === 'Other cards' ? why : title,
    }
  })
  const rank = (row: PileRow): number => (row.now ? 0 : row.use ? 1 : row.why !== '' ? 2 : 3)
  return [...buried, ...exiled].sort((a, b) => rank(a) - rank(b))
}

/** A card of the list as it is drawn; `told` ones say why on a second line. */
export interface PileLine {
  row: PileRow
  told: boolean
}

/** What a list draws: the graveyard's cards, then the exile's under a caption. */
export interface PileFit {
  graveyard: readonly PileLine[]
  exile: readonly PileLine[]
  /** The cards that matter and have no line: the last line drawn counts them at its end. */
  more: number
}

/** The heights of a list's lines in px: a name, a name with its reason, the caption over the exile's cards. */
export interface PileHeights {
  line: number
  tall: number
  caption: number
}

/**
 * What fits `height` px. The cards that matter come first, each with its reason; where the reasons do not all fit, the
 * cards that can be used keep theirs the longest, then every card is a name. A card that only lies there gets a line
 * once all that matter have theirs. What then does not fit is counted at the end of the last line.
 */
export function fitPile(rows: readonly PileRow[], height: number, heights: PileHeights): PileFit {
  const { line, tall, caption } = heights
  const matter = rows.filter((row) => row.now || row.why !== '')
  const chosen: PileLine[] = []
  let left = height
  let captioned = false
  const take = (row: PileRow, told: boolean): boolean => {
    const head = row.zone === 'exile' && !captioned ? caption : 0
    const size = (told ? tall : line) + head
    if (size > left) return false
    left -= size
    captioned ||= row.zone === 'exile'
    chosen.push({ row, told })
    return true
  }
  for (const row of matter) if (!(row.why !== '' && take(row, true)) && !take(row, false)) break
  const more = matter.length - chosen.length
  if (more === 0) for (const row of rows.slice(matter.length)) if (!take(row, false)) break
  return {
    graveyard: chosen.filter(({ row }) => row.zone === 'graveyard'),
    exile: chosen.filter(({ row }) => row.zone === 'exile'),
    more: chosen.length === 0 ? 0 : more,
  }
}
