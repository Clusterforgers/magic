/** The fixture as a spectator sees it from any side (`?watch=`), and as a player who is watched does (`?watched=`). */
import type { PlayState } from '@/play/store'
import { indexById } from '@/play/view'
import type { ObjectView, PlayerId, WatcherView } from '@/protocol/generated'

/** Ids of the cards dealt here start past every id of the fixture. */
const DEALT = 900_000

const inHand = (object: ObjectView, seat: PlayerId): boolean =>
  typeof object.zone === 'object' && 'Hand' in object.zone && object.zone.Hand === seat

/**
 * `state` watched from the side of `side`, or from the table's (null), as the server would send it: that player's hand
 * open unless they hide it (`hiding`), every other one face down. Each hand shows as many cards as its player holds, the
 * first seat's own cards again.
 */
export function watchedFrom(state: PlayState, side: PlayerId | null, tableOnly = state.tableOnly): PlayState {
  const { view } = state
  if (view === null) return state
  const from = tableOnly ? null : side
  const hiding = view.hiding ?? []
  const open = from !== null && !hiding.includes(from)
  const models = view.objects.filter((object) => view.players.some(({ seat }) => inHand(object, seat)))
  const count = view.players.find((player) => player.seat === from)?.hand.count ?? 0
  const dealt = !open
    ? []
    : Array.from({ length: count }, (_, at): ObjectView[] => {
        const model = models[at % Math.max(1, models.length)]
        return model === undefined
          ? []
          : [{ ...model, id: DEALT + at, owner: from, controller: from, zone: { Hand: from } }]
      }).flat()
  const kept = view.objects.filter((object) => !models.includes(object))
  // The models stay in the store out of every zone's list, so a later side is dealt from them again.
  const objects = [...kept, ...models.map((model) => ({ ...model, zone: { Hand: -1 } })), ...dealt]
  return {
    ...state,
    seat: from ?? view.players.length,
    watchSide: from,
    tableOnly,
    pending: null,
    watchers: [],
    objectsById: indexById(objects),
    view: {
      ...view,
      viewer: from ?? view.players.length,
      spectator: true,
      objects,
      players: view.players.map((player) => ({
        ...player,
        hand: {
          count: player.hand.count,
          cards: open && player.seat === from ? dealt.map((object) => object.id) : null,
        },
      })),
    },
  }
}

/** Names for the people who watch the fixture, the first on the viewer's side. */
const NAMES = ['Gina', 'Hal', 'Ivo', 'Jun', 'Kim', 'Leo', 'Mia', 'Nora']

/** `count` people who watch: every second one from a player's side, in turn, the others from the table's. */
export function devWatchers(count: number, seats: number, viewer: PlayerId): WatcherView[] {
  return Array.from({ length: count }, (_, at) => ({
    name: NAMES[at % NAMES.length] ?? 'Gina',
    ...(at % 2 === 0 ? { side: (viewer + at / 2) % seats } : {}),
    ...(at === 3 ? { table_only: true } : {}),
  }))
}
