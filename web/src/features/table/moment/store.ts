/** The moments standing over the table: the store that holds them, ends each on its own timer, and the watch that fills it from the play store. */
import { createContext, useContext } from 'react'
import { createStore } from 'zustand/vanilla'
import type { StoreApi } from 'zustand/vanilla'
import { browserTimers } from '@/net/timers'
import type { Timers } from '@/net/timers'
import type { PlayStore } from '@/play/store'
import type { DecisionKind } from '@/protocol/generated'
import { batchBetween } from '../fx/batch'
import { LEAST_MS, askedCards, momentMs, momentsOf, withMoments } from './moments'
import type { Moment } from './moments'

/** What stands now. Replaced, never changed. */
export interface MomentsState {
  readonly items: readonly Moment[]
}

/** The moments of one table. */
export interface Moments {
  readonly store: StoreApi<MomentsState>
  /** Puts moments on show, each going by itself after `momentMs`; the oldest go when there are too many. */
  show(moments: readonly Moment[]): void
  /** Ends one moment now (a click, Escape or the Dismiss button). */
  dismiss(key: string): void
  /** The viewer plays on: each moment goes once it has stood `LEAST_MS`, now for one that has. */
  playOn(): void
  /** Ends every moment now and cancels the timers. */
  clear(): void
}

/** A table's moments with nothing on show; `timers` is the clock the moments end on (the browser's by default). */
export function createMoments(timers: Timers = browserTimers): Moments {
  const store = createStore<MomentsState>(() => ({ items: [] }))
  const waiting = new Map<string, number>()
  const since = new Map<string, number>()
  const set = (items: readonly Moment[]): void => store.setState({ items })

  function dismiss(key: string): void {
    const timer = waiting.get(key)
    if (timer !== undefined) timers.clearTimeout(timer)
    waiting.delete(key)
    since.delete(key)
    const { items } = store.getState()
    if (items.some((moment) => moment.key === key)) set(items.filter((moment) => moment.key !== key))
  }

  return {
    store,
    show(moments) {
      if (moments.length === 0) return
      const items = withMoments(store.getState().items, moments)
      // A moment pushed out by newer ones keeps no timer.
      for (const [key, timer] of waiting)
        if (!items.some((moment) => moment.key === key)) {
          timers.clearTimeout(timer)
          waiting.delete(key)
          since.delete(key)
        }
      for (const moment of items)
        if (!waiting.has(moment.key)) {
          since.set(moment.key, timers.now())
          waiting.set(
            moment.key,
            timers.setTimeout(() => dismiss(moment.key), momentMs(moment)),
          )
        }
      set(items)
    },
    dismiss,
    playOn() {
      for (const [key, from] of [...since]) {
        const left = LEAST_MS - (timers.now() - from)
        if (left <= 0) {
          dismiss(key)
          continue
        }
        const timer = waiting.get(key)
        if (timer !== undefined) timers.clearTimeout(timer)
        waiting.set(
          key,
          timers.setTimeout(() => dismiss(key), left),
        )
      }
    },
    clear() {
      for (const timer of waiting.values()) timers.clearTimeout(timer)
      waiting.clear()
      since.clear()
      if (store.getState().items.length > 0) set([])
    },
  }
}

/** How many entries before a batch are searched for the spell that is resolving. */
const LOOK_BACK = 200

/** Whether the viewer is asked for attackers, blockers or cards, which are pressed where a moment stands. */
const asksUnderneath = (kind: DecisionKind | undefined): boolean =>
  typeof kind === 'object' &&
  ('DeclareAttackers' in kind || 'DeclareBlockers' in kind || askedCards(kind).length > 0)

/**
 * Puts the moments of every batch the play store applies from now on on show; returns the function that stops
 * watching. An answer of the viewer and a
 * question answered under them (attackers, blockers, cards) end those they had time to see, and a reveal of the very cards
 * a question now offers is not told twice. A snapshot (a resync, a reconnect) is no batch, so it replays nothing.
 */
export function watchMoments(store: PlayStore, moments: Moments): () => void {
  // What the viewer's questions showed since they last had priority: an ability may ask about several cards in a row and
  // reveal them all after.
  let asked = new Set(askedCards(store.getState().pending?.decision.kind))
  return store.subscribe((next, prev) => {
    const seen = asked
    if (next.pending !== null && next.pending.id !== prev.pending?.id) {
      const { kind } = next.pending.decision
      asked = new Set('Priority' in kind ? [] : [...asked, ...askedCards(kind)])
    }
    if (next.answered !== null && next.answered !== prev.answered) moments.playOn()
    const kind = next.pending?.decision.kind
    const underneath = asksUnderneath(kind)
    if (underneath && next.pending?.id !== prev.pending?.id) moments.playOn()
    const step = batchBetween(prev, next)
    if (step === null) return
    const nameOf = (id: number): string | undefined =>
      step.after.objectsById[id]?.name ?? step.before.objectsById[id]?.name ?? next.logNames[id]
    const from = next.log.length - step.entries.length
    const earlier = next.log.slice(Math.max(0, from - LOOK_BACK), from)
    moments.show(
      momentsOf({
        entries: step.entries,
        earlier,
        nameOf,
        viewer: next.view?.spectator === true ? null : next.seat,
        asked: seen,
      }).filter(
        (moment) =>
          moment.kind !== 'reveal' || !moment.cards.every(({ id }) => askedCards(kind).includes(id)),
      ),
    )
    if (underneath) moments.playOn()
  })
}

/** The moments of the table around the caller; outside a table nothing is ever shown. */
export const MomentsContext = createContext<Moments>(createMoments())

/** The moments of the table around the caller. */
export function useMoments(): Moments {
  return useContext(MomentsContext)
}
