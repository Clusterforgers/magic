/** Why the server passes for the viewer and where that is changed, in one line for the strip. Only this seat ever reads it. */
import type { PlayState } from '@/play/store'
import { yieldKeyOf } from './StackYieldMenu'
import { usePlay } from '@/features/game/gameContext'
import { ownDecision } from './prompt/ownDecision'
import { useIsReplay } from './tableOptions'
import { priorityHolders, STEP_LABEL, waitingOn } from './turnText'
import { stopState, turnSide } from './stops/stopModel'

/** What the strip says while the server passes for this seat, which has nothing to press. */
export const PASSING = 'Passing for you'

/**
 * "Passing for you: no stop at Upkeep", or "…: you always pass Soul Warden" over an ability the seat lets go by. It never
 * says that the seat has nothing to play, which its next stop would deny. A pass the seat asked for (a yield) has its
 * own line with the button that ends it, so the strip gives no second reason, and neither where a stop is held.
 */
export function passingText(state: PlayState): string {
  const { view, seat, stops, yielding, autoYields } = state
  if (view === null || seat === null || yielding !== null) return PASSING
  const top = view.stack.cards?.at(-1)
  const key = yieldKeyOf(top === undefined ? undefined : state.objectsById[top])
  if (key !== null && autoYields.some((held) => held.name === key.name && held.text === key.text))
    return `${PASSING}: you always pass ${key.name}`
  const { step, active } = view.turn
  if (stopState(stops, turnSide(active, seat, view.house_rules?.teams), step) !== 'off') return PASSING
  return `${PASSING}: no stop at ${STEP_LABEL[step]}`
}

/** Whether the server passes for this seat now: it holds priority, is asked nothing and waits for nobody. */
export function usePassing(): boolean {
  const replay = useIsReplay()
  return usePlay((state) => {
    const { view, seat } = state
    const priority = view?.priority ?? null
    return (
      !replay &&
      view?.stage === 'Turns' &&
      view.spectator !== true &&
      seat !== null &&
      priority !== null &&
      priorityHolders(priority).includes(seat) &&
      ownDecision(state) === null &&
      waitingOn(state).kind === 'idle'
    )
  })
}

/** The same in a strip too narrow for the step's name: that nothing stops here, not where. */
export function passingShort(text: string): string {
  return text.startsWith(`${PASSING}: no stop at`) ? 'Passing: no stop here' : text
}
