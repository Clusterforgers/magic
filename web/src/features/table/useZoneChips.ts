import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { PlayerId } from '@/protocol/generated'
import { hasMore, listOf } from './deckLists'
import { playerOf, shownHandOf } from './selectors'

/** Which hidden zones of `seat` the chips of its board count (`BoardZones`): a hand and a library the viewer may open. */
export function useZoneChips(seat: PlayerId): { hand: boolean; library: boolean } {
  return usePlay(
    useShallow((state) => {
      const player = playerOf(state, seat)
      const you = state.seat === seat
      return {
        hand: player !== undefined && shownHandOf(player, you) !== null,
        library: !you && hasMore(listOf(state.deckLists, seat)),
      }
    }),
  )
}
