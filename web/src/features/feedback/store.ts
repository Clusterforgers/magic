/** Whether the feedback window is open, and what the table it was opened from adds. */
import { createStore } from 'zustand'
import type { Step } from '@/protocol/generated'

/** What a table knows about the moment feedback was opened there. */
export interface AtTable {
  /** Where: at the table, watching one, or in a replay. */
  page: 'table' | 'watching' | 'replay'
  /** The game's id, never its address: that holds a seat's key. */
  game: string | null
  turn: number | null
  /** The round, which the table shows in place of the turn. */
  round: number | null
  step: Step | null
}

interface WindowState {
  open: boolean
  /** The moment at the table, or none on another page. */
  table: AtTable | null
}

/** The feedback window of the page. */
export const feedbackWindow = createStore<WindowState>(() => ({ open: false, table: null }))

/** Opens the window; from a table with the moment it is in. */
export const openFeedback = (table: AtTable | null = null): void =>
  feedbackWindow.setState({ open: true, table })

/** Closes the window; what is written stays as a draft. */
export const closeFeedback = (): void => feedbackWindow.setState({ open: false })
