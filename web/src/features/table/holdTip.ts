/** The one tip of a phone's table that no control shows: holding a card reads it. It is told once in a browser. */
import { createStore } from 'zustand/vanilla'

/** The `localStorage` key that says the tip was told in this browser. */
export const HOLD_TIP_KEY = 'table-hold-tip'

/** Whether the tip stands at the table now. */
export const holdTipStore = createStore<{ told: boolean }>(() => ({ told: false }))

/** Whether a browser was told already; true where storage is missing, so it never nags. */
export function holdTipTold(): boolean {
  try {
    return window.localStorage.getItem(HOLD_TIP_KEY) !== null
  } catch {
    return true
  }
}

/** Shows the tip and remembers that it was told. */
export function tellHoldTip(): void {
  try {
    window.localStorage.setItem(HOLD_TIP_KEY, 'told')
  } catch {
    // Storage refused: the tip may come again next time, which is harmless.
  }
  holdTipStore.setState({ told: true })
}

/** Takes the tip away for good: a card was held, so the player knows. */
export function learnedHold(): void {
  if (holdTipStore.getState().told) holdTipStore.setState({ told: false })
  else if (!holdTipTold()) {
    tellHoldTip()
    holdTipStore.setState({ told: false })
  }
}
