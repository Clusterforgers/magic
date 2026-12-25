/** The one tip of a phone's table that no control shows: holding a card reads it. It is told once in a browser. */
import { createStore } from 'zustand/vanilla'

/** The `localStorage` key that says the tip was told in this browser. */
export const HOLD_TIP_KEY = 'table-hold-tip'

/** The `localStorage` key of how often a card was read in this browser. */
export const READS_KEY = 'table-card-reads'
/** After this many cards read, the hovered panel says no longer how to go on. */
export const READS_KNOWN = 3

/** Whether the player still has to learn how a card is read; false where storage is missing. */
export function readingIsNew(): boolean {
  try {
    return Number(window.localStorage.getItem(READS_KEY) ?? 0) < READS_KNOWN
  } catch {
    return false
  }
}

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

/** A card was held, or read by its key or a right click: the tip goes for good, and the panel's own words after a few. */
export function learnedHold(): void {
  try {
    if (readingIsNew())
      window.localStorage.setItem(READS_KEY, String(Number(window.localStorage.getItem(READS_KEY) ?? 0) + 1))
  } catch {
    // Storage refused: the words stay away.
  }
  if (holdTipStore.getState().told) holdTipStore.setState({ told: false })
  else if (!holdTipTold()) {
    tellHoldTip()
    holdTipStore.setState({ told: false })
  }
}
