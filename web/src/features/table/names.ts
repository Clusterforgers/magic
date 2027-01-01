import { useCallback } from 'react'
import { useGame, usePlay } from '@/features/game/gameContext'
import { seatName } from '@/features/game/useGameInfo'
import type { PlayerId } from '@/protocol/generated'
import { briefName } from './commander'
import { voiced } from './speech'
import { useIsReplay } from './tableOptions'

/** Turns a seat number into the player's name ("Seat 3" until the server has told us). */
export type SeatNamer = (seat: PlayerId) => string

/**
 * The seat-name function of the game around the caller; it changes only when the lookup does. The boss of a Delves fight
 * is called by the name before its epithet ("Old Gnarl" for "Old Gnarl, the Moon-Howler"), as it stands in every line of
 * the table; the pages of the run say the whole name.
 */
export function useSeatNamer(): SeatNamer {
  const { lookup } = useGame()
  const boss = usePlay((state) => state.view?.players.find((player) => player.boss != null)?.seat ?? null)
  return useCallback(
    (seat) => (seat === boss ? briefName(seatName(lookup, seat)) : seatName(lookup, seat)),
    [lookup, boss],
  )
}

/** The seat the viewer plays, or null for a spectator (on whichever side), in a film and before the Welcome. */
export function useViewerSeat(): PlayerId | null {
  const replay = useIsReplay()
  return usePlay((state) => (replay || state.view?.spectator === true ? null : state.seat))
}

/** The seat namer that marks the viewer's own seat (`voiced`), for words `speak` turns to second person. */
export function useVoicedNamer(): SeatNamer {
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  return useCallback((seat) => voiced(name, viewer)(seat), [name, viewer])
}
