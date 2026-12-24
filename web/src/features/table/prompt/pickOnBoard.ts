/**
 * View table and Pick on board: the window over the boards may be put away to look at the table (V), and where some of
 * its cards lie on the table, the table's own marked cards are then chosen in place (two copies of one creature, told
 * apart by where they stand). The prompt's home owns the switch, so its Show choices answer stands beside Confirm while
 * the window is away.
 */
import { createContext, useCallback, useContext, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { usePromptKeys } from './usePromptKeys'

/** What a prompt's home tells its card choice about Pick on board. */
export interface PickOnBoard {
  /** The overlay is hidden and the table takes the presses. */
  hidden: boolean
  /** Whether the table takes presses for the choice while the window is away. */
  onTable: boolean
  /** Whether a window is on show that can be put away, and whether the table then takes presses for the choice. */
  offer(on: boolean, onTable?: boolean): void
  /** Hides or shows the overlay. */
  flip(): void
}

/** The switch of the prompt around the caller; none outside a prompt's layout. */
export const PickOnBoardContext = createContext<PickOnBoard | null>(null)

/** The home's side of Pick on board: the context value and whether it is offered. */
export function usePickOnBoardHost(): { value: PickOnBoard; offered: boolean } {
  const [offered, setOffered] = useState(false)
  const [onTable, setOnTable] = useState(false)
  const [peek, setPeek] = useState(false)
  const hidden = offered && peek
  // The switch is a button in the overlay while the cards show and in the home while they hide: focus follows it.
  const refocus = useRef(false)
  const flip = useCallback(() => {
    refocus.current = (document.activeElement?.closest('[data-slot="pick-on-board"]') ?? null) !== null
    setPeek((was) => !was)
  }, [])
  useLayoutEffect(() => {
    if (!refocus.current) return
    refocus.current = false
    document.querySelector<HTMLElement>('[data-slot="pick-on-board"]')?.focus()
  }, [hidden])
  usePromptKeys({ v: flip }, offered)
  // A choice that stops offering it (answered, or its cards left the table) starts the next one with its cards shown.
  const offer = useCallback((on: boolean, table = false) => {
    setOffered(on)
    setOnTable(table)
    if (!on) setPeek(false)
  }, [])
  const value = useMemo(() => ({ hidden, onTable, offer, flip }), [hidden, onTable, offer, flip])
  return { value, offered }
}

/** A window's side: offers to be put away while `on` (`onTable`: its cards can be pressed there), and reads whether it is. */
export function usePickOnBoard(on: boolean, onTable = false): PickOnBoard | null {
  const pick = useContext(PickOnBoardContext)
  const offer = pick?.offer
  useLayoutEffect(() => {
    if (offer === undefined || !on) return undefined
    offer(true, onTable)
    return undefined
  }, [offer, on, onTable])
  useLayoutEffect(() => {
    if (offer === undefined || !on) return undefined
    return () => offer(false)
  }, [offer, on])
  return pick
}
