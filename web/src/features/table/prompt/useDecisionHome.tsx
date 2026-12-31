/** The table's decision homes as elements, and the home of the decision on hand (`home.ts` joined with the table). */
import { createContext, useContext, useLayoutEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { SideContext } from '../sideContext'
import { askedAtCard, cardElement } from './cardBox'
import { kindKey } from './detail/asking'
import { decisionHome } from './home'
import type { Home } from './home'
import { ownDecision } from './ownDecision'

/** The elements a decision is drawn into, one for each home, and whether the table is a phone's. */
export interface HomeSlots {
  phone: boolean
  /** The table is a phone's, upright or on its side. */
  small: boolean
  panel: HTMLElement | null
  dock: HTMLElement | null
  bar: HTMLElement | null
  /** A phone's line of take-backs and stops, where priority's Stack chip stands beside them. */
  barLine: HTMLElement | null
  /** The room beside a phone's Stops button, where priority's sentence stands while the note on the stack has the line under it. */
  barLead: HTMLElement | null
  setPanel(element: HTMLElement | null): void
  setDock(element: HTMLElement | null): void
  setBar(element: HTMLElement | null): void
  setBarLine(element: HTMLElement | null): void
  setBarLead(element: HTMLElement | null): void
}

/** Provided by `HomeSlotsProvider` at a table; none elsewhere, where a prompt draws in place. */
export const HomeSlotsContext = createContext<HomeSlots | null>(null)

/** Holds the elements of the homes a table draws (`decision-panel`, `decision-dock`, `decision-bar`). */
export function HomeSlotsProvider({
  phone,
  small = phone,
  children,
}: {
  phone: boolean
  small?: boolean
  children: ReactNode
}) {
  const [panel, setPanel] = useState<HTMLElement | null>(null)
  const [dock, setDock] = useState<HTMLElement | null>(null)
  const [bar, setBar] = useState<HTMLElement | null>(null)
  const [barLine, setBarLine] = useState<HTMLElement | null>(null)
  const [barLead, setBarLead] = useState<HTMLElement | null>(null)
  const value = useMemo<HomeSlots>(
    () => ({
      phone,
      small,
      panel,
      dock,
      bar,
      barLine,
      barLead,
      setPanel,
      setDock,
      setBar,
      setBarLine,
      setBarLead,
    }),
    [phone, small, panel, dock, bar, barLine, barLead],
  )
  return <HomeSlotsContext value={value}>{children}</HomeSlotsContext>
}

/** The home of a decision of `kind` at this table; null outside a table. */
export function useHomeOf(kind: string): Home | null {
  const slots = useContext(HomeSlotsContext)
  const side = useContext(SideContext)
  if (slots === null) return null
  return decisionHome(kind, side === null ? null : { kind: side.kind, open: side.open, tab: side.tab }, {
    phone: slots.phone,
  })
}

/** The home of the decision this seat must answer. */
export interface DecisionHome {
  home: Home | null
  /** The home's element, null before it is in the page; a box at a card makes its own. */
  element: HTMLElement | null
  /** Where the decision would stand were it not at its card: the panel still shows the asking card there. */
  base: Home | null
  /** The card the box stands at. */
  card: ObjectId | null
}

/** Which home the decision this seat must answer has, its element and its card. */
export function useDecisionHome(): DecisionHome {
  const kind = usePlay((state) => {
    const own = ownDecision(state)
    return own === null ? '' : kindKey(own.decision.kind)
  })
  const base = useHomeOf(kind)
  const slots = useContext(HomeSlotsContext)
  // The card that asks how it is used, where the table draws it; a phone keeps the bar under the thumb.
  const asks = usePlay((state) => {
    const own = ownDecision(state)
    if (own === null || typeof own.decision.kind !== 'object') return null
    const options: unknown = Object.values(own.decision.kind)[0]
    if (!askedAtCard(kindKey(own.decision.kind), options)) return null
    const { source } = options as { source?: ObjectId }
    return source ?? null
  })
  const wanted = slots === null || slots.phone ? null : asks
  const [drawn, setDrawn] = useState<ObjectId | null>(null)
  useLayoutEffect(() => {
    setDrawn(wanted !== null && cardElement(wanted) !== null ? wanted : null)
  }, [wanted])
  const card = wanted !== null && drawn === wanted ? wanted : null
  if (card !== null) return { home: 'card', element: null, base, card }
  return {
    home: base,
    element: base === null || base === 'card' || slots === null ? null : slots[base],
    base,
    card: null,
  }
}
