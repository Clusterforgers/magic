/** Everybody at the table one can call, the players first; not the one who writes. */
import { useMemo } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import { mySeat } from '@/play/store'
import { useSeatNamer } from '@/features/table/names'
import { sameWho, selfWho, watchedPeople } from '@/play/talk'
import type { ChatPerson } from '@/protocol/generated'

/** The people of the table without this page's own; the same list until somebody comes, leaves or is renamed. */
export function usePeople(): readonly ChatPerson[] {
  const name = useSeatNamer()
  const seat = usePlay(mySeat)
  const watcher = usePlay((state) => state.chatSelf)
  const watchers = usePlay((state) => state.watchers)
  // In the lobby an open seat has no name and nobody to call.
  const seats = usePlay(
    useShallow((state) =>
      state.view === null
        ? (state.lobby?.seats ?? []).filter((entry) => entry.name !== '').map((entry) => entry.seat)
        : state.view.players.map((player) => player.seat),
    ),
  )
  return useMemo(() => {
    const me = selfWho({ seat, watcher })
    const players = seats.map((each): ChatPerson => ({ who: { Seat: each }, name: name(each) }))
    return [...players, ...watchedPeople(watchers)].filter(
      (person) => me === null || !sameWho(person.who, me),
    )
  }, [name, seat, watcher, watchers, seats])
}
