/** What a card names besides itself, read from the store by name: its host, its attachments and what they give, its partner, its original and its front face. */
import { useMemo } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { LastingView, ObjectId, ObjectView, PlayerId } from '@/protocol/generated'
import { attachedWords, attachesOf } from './attachMarks'
import type { CardNews, Links } from './cardModel'
import { newsOf } from '@/play/sinceTurn'
import type { News } from '@/play/sinceTurn'
import { doingOf } from './doing'
import type { Doing } from './doing'
import { useSeatNamer, useViewerSeat } from './names'
import { useFrontFaceName } from './printed'
import { isActiveSeat } from './selectors'
import { useDoors } from './useDoors'
import { useStable } from './useStable'

/** The name of the creature a creature is paired with: hidden when the viewer may not look at it, or not in the store. */
function partnerName(partner: ObjectView | undefined): string {
  return partner === undefined || partner.name === '' ? 'a face-down creature' : partner.name
}

const NO_WAITS: readonly LastingView[] = []
const NO_DOING: readonly Doing[] = []
const NO_IDS: readonly ObjectId[] = []

/**
 * What is new about the card or pile `ids` since the viewer's last turn, until their first play: the news most of them
 * share, with their number where the rest have none. The same object until it changes.
 */
export function useNews(ids: readonly ObjectId[]): CardNews | undefined {
  const key = usePlay((state) => {
    if (state.since?.open !== true) return ''
    const counts = new Map<News, number>()
    for (const id of ids) {
      const object = state.objectsById[id]
      const news = object === undefined ? null : newsOf(state.since, object)
      if (news !== null) counts.set(news, (counts.get(news) ?? 0) + 1)
    }
    const [most] = [...counts].sort(([, a], [, b]) => b - a)
    const seat = state.objectsById[ids[0] ?? -1]?.controller
    const idle = seat !== undefined && !isActiveSeat(state, seat)
    return most === undefined
      ? ''
      : `${most[0]} ${most[1] === ids.length ? '' : most[1]} ${idle ? 'idle' : ''}`
  })
  return useMemo(() => {
    const [what, count, idle] = key.split(' ')
    return what === undefined || what === ''
      ? undefined
      : {
          what: what as News,
          count: count === undefined || count === '' ? undefined : Number(count),
          idle: idle === 'idle',
        }
  }, [key])
}

/** How many permanents came to `seat`'s board since the viewer's last turn, until their first play. */
export const useNewCount = (seat: PlayerId): number =>
  usePlay((state) =>
    state.since?.open === true
      ? Object.values(state.objectsById).filter(
          (object) => object.controller === seat && newsOf(state.since, object) === 'New',
        ).length
      : 0,
  )

/** What resolved abilities left on `object` (`doing.ts`); the same list until its words change. */
function useDoing(object: ObjectView | undefined): readonly Doing[] {
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const id = object?.id
  const waits = usePlay(
    useStable((state) => {
      const lasting = state.view?.lasting
      if (lasting === undefined || id === undefined) return NO_WAITS
      const own = lasting.filter((entry) => entry.waits === true && entry.about?.includes(id) === true)
      return own.length === 0 ? NO_WAITS : own
    }),
  )
  const named = [
    ...(object?.exiled_with ?? []),
    ...(object?.chosen_object === undefined ? [] : [object.chosen_object]),
  ]
  const names = usePlay(useShallow((state) => named.map((other) => state.objectsById[other]?.name ?? '')))
  return useMemo(() => {
    if (object === undefined) return NO_DOING
    const known = new Map<ObjectId, string>(
      [
        ...(object.exiled_with ?? []),
        ...(object.chosen_object === undefined ? [] : [object.chosen_object]),
      ].map((other, at) => [other, names[at] ?? '']),
    )
    const card = (other: ObjectId) => ({ name: known.get(other) ?? '' })
    const found = doingOf(object, { name, viewer, card, waits })
    return found.length === 0 ? NO_DOING : found
  }, [object, name, viewer, waits, names])
}

/** The links of a card; a new object only when a name changes, so a memoised card redraws for nothing else. */
export function useLinks(object: ObjectView | undefined): Links {
  const namer = useSeatNamer()
  // An Aura on a permanent is "on" that permanent's name; a Curse on a player, on the player's.
  const objectHost = usePlay((state) =>
    object?.attached_to === undefined ? undefined : state.objectsById[object.attached_to]?.name,
  )
  const host =
    objectHost ?? (object?.attached_player === undefined ? undefined : namer(object.attached_player))
  const attachments = usePlay(
    useShallow((state) =>
      (object?.attachments ?? []).flatMap((at) => {
        const attachment = state.objectsById[at]
        return attachment === undefined ? [] : [attachment]
      }),
    ),
  )
  const id = object?.id
  const controller = object?.controller
  const attaches = useMemo(
    () => (id === undefined || controller === undefined ? [] : attachesOf({ id, controller }, attachments)),
    [id, controller, attachments],
  )
  const spoken = useMemo(() => attachedWords(attaches, namer), [attaches, namer])
  const copyOf = usePlay((state) =>
    object?.copy?.of === undefined ? undefined : state.objectsById[object.copy.of]?.name,
  )
  const frontFace = useFrontFaceName(object)
  const doors = useDoors(object)
  const partner = usePlay((state) =>
    object?.paired_with === undefined ? undefined : partnerName(state.objectsById[object.paired_with]),
  )
  const protectorSeat = object?.protector
  const protector = protectorSeat === undefined ? undefined : namer(protectorSeat)
  const doing = useDoing(object)
  const news = useNews(object === undefined ? NO_IDS : [object.id])
  return useMemo(
    () => ({ host, attaches, spoken, copyOf, frontFace, partner, doors, protector, doing, news }),
    [host, attaches, spoken, copyOf, frontFace, partner, doors, protector, doing, news],
  )
}
