import { createStore } from 'zustand/vanilla'
import type { TutorialId } from './tutorials'

/**
 * The page tour on show: which, its part and its stop; null while none runs. Apart from the tours themselves
 * (`pageTours.ts`), so the root layout watches it without loading them.
 */
export const pageTourStore = createStore<{ tour: TutorialId | null; part: number; stop: number }>(() => ({
  tour: null,
  part: 0,
  stop: 0,
}))
