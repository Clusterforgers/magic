import { usePlay } from '@/features/game/gameContext'
import { teamIsOut } from '../selectors'

/** Whether somebody watches this player's game, so that the eye stands in the top bar. */
export function useWatched(): boolean {
  return usePlay((state) => state.watchers.length > 0 && state.view?.spectator !== true && !teamIsOut(state))
}
