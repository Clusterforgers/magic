/** Where a spectator sits at a running table, and the moves between the sides. */
import { useCallback } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { useGame, usePlay } from '@/features/game/gameContext'
import type { PlayState } from '@/play/store'
import type { PlayerId } from '@/protocol/generated'
import { playerOf, teamIsOut } from '../selectors'
import { useIsReplay } from '../tableOptions'

/** Whether `seat` keeps its hand from the spectator who looks. */
export function hidesHand(state: PlayState, seat: PlayerId): boolean {
  return state.view?.hiding?.includes(seat) === true
}

/** A spectator's place: `side` is the player beside whom they sit, null on the table's side. */
export interface Watching {
  side: PlayerId | null
  /** The account holds or held a seat here, so there is no side to change to. */
  tableOnly: boolean
  /** It is a player who is out with their team: they sit at the table's side until they choose another. */
  out: boolean
}

/** The place of a spectator of a running game or of a player who is out of it; null for one who plays and in a replay, which turns its table itself. */
export function useWatching(): Watching | null {
  const replay = useIsReplay()
  const live = usePlay((state) => state.view?.spectator === true || teamIsOut(state))
  const place = usePlay(
    useShallow((state) => ({ side: state.watchSide, tableOnly: state.tableOnly, out: teamIsOut(state) })),
  )
  return live && !replay ? place : null
}

/** Moves the spectator to the side of a seat, or to the table's (null). */
export function useWatchFrom(): (seat: PlayerId | null) => void {
  const { session } = useGame()
  return useCallback(
    (seat) => {
      session.watchFrom(seat)
    },
    [session],
  )
}

/** Whether the spectator may move to the side of `seat`: not a player, not there already, and not on the table's side for good. */
export function useWatchable(seat: PlayerId): boolean {
  const watching = useWatching()
  const gone = usePlay((state) => playerOf(state, seat)?.lost != null)
  if (watching === null || watching.tableOnly || watching.side === seat) return false
  // Who is out has no hand left to look at, least of all their own.
  return !watching.out || !gone
}
