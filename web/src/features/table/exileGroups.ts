/** The cards of an exile pile in groups (pure): by who may play them, by the permanent that holds them, then the rest. */
import type { ObjectId, ObjectView, PlayerId } from '@/protocol/generated'
import { durationWords } from './doing'
import { joinWords } from './eventText'
import type { SeatNamer } from './names'

/** Cards of one pile that share who may play them and what holds them. */
export interface ExileGroup {
  key: string
  /** The heading: "You may play until end of turn (Light Up the Stage)", "Held by Bo's Banisher Priest". */
  title: string
  ids: ObjectId[]
}

/** What the headings need to know besides the cards. */
export interface ExileContext {
  name: SeatNamer
  /** The seat that looks, addressed as "you"; null for a spectator. */
  viewer: PlayerId | null
  /** The permanent that holds a card in exile, if any. */
  holder: (id: ObjectId) => Pick<ObjectView, 'id' | 'name' | 'controller'> | undefined
}

/** Every permanent that holds cards in exile, by the cards it holds. */
export function holdersOf(objects: Iterable<ObjectView>): Map<ObjectId, ObjectView> {
  const holders = new Map<ObjectId, ObjectView>()
  for (const object of objects) for (const held of object.exiled_with ?? []) holders.set(held, object)
  return holders
}

type Exiled = Pick<ObjectView, 'id' | 'playable'>

/** Who may play `card` until when and by what, or null when nobody may. */
function playWords(card: Exiled, holder: string | undefined, at: ExileContext): string | null {
  const plays = card.playable ?? []
  if (plays.length === 0) return null
  const parts = plays.map((play) => {
    const who = play.player === at.viewer ? 'You' : at.name(play.player)
    const until = play.duration === undefined ? '' : ` ${durationWords(play.duration, play.by, at)}`
    // The permanent that holds the card is named after it.
    const by = play.source === holder ? '' : ` (${play.source})`
    return `${who} may play${until}${by}`
  })
  return joinWords([...new Set(parts)])
}

/**
 * The pile `cards` in groups, each in the order of the pile: what the viewer may play, what others may, what a permanent
 * holds, the rest ("Other cards"). A pile that nobody may play from and nothing holds is one group without a title.
 */
export function exileGroups(cards: readonly Exiled[], at: ExileContext): ExileGroup[] {
  const groups = new Map<string, ExileGroup & { rank: number }>()
  for (const card of cards) {
    const holder = at.holder(card.id)
    const play = playWords(card, holder?.name, at)
    const whose = holder?.controller === at.viewer ? 'your' : `${holder && at.name(holder.controller)}'s`
    const held =
      holder === undefined ? null : `eld by ${whose} ${holder.name === '' ? 'face-down card' : holder.name}`
    const mine = card.playable?.some((one) => one.player === at.viewer) === true
    const rank = mine ? 0 : play !== null ? 1 : held !== null ? 2 : 3
    const title =
      play !== null
        ? `${play}${held === null ? '' : `, h${held}`}`
        : held === null
          ? 'Other cards'
          : `H${held}`
    // Two permanents of one name are two groups.
    const key = `${rank}:${holder?.id ?? ''}:${title}`
    const group = groups.get(key)
    if (group === undefined) groups.set(key, { key, title, ids: [card.id], rank })
    else group.ids.push(card.id)
  }
  const sorted = [...groups.values()].sort((a, b) => a.rank - b.rank)
  const plain = sorted.every((group) => group.rank === 3)
  return sorted.map(({ key, title, ids }) => ({ key, title: plain ? '' : title, ids }))
}
