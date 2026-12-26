/**
 * How the active prompt marks cards. A prompt publishes a mark per card id and what a click on a marked card does;
 * each `Card` subscribes to its own id only, so publishing redraws exactly the cards whose mark changed.
 */
import {
  createContext,
  useCallback,
  useContext,
  useId,
  useLayoutEffect,
  useRef,
  useSyncExternalStore,
  useMemo,
} from 'react'
import { flushSync } from 'react-dom'
import type { ObjectId } from '@/protocol/generated'
import type { Highlight } from '../cardModel'
import { NO_PILES } from './attackPiles'
import type { Piles } from './attackPiles'

/**
 * What a click on a marked card does: it gets the card's id and the element clicked, which a popup anchors at, and for a
 * pile of equal cards drawn as one (`Piles`) all of them.
 */
export type CardSelect = (id: ObjectId, from?: HTMLElement, pile?: readonly ObjectId[]) => void

/** The mark of every card a prompt cares about; a card that is not in the map is not marked. */
export type CardMarks = ReadonlyMap<ObjectId, Highlight>

/** A map with no marks. */
export const NO_MARKS: CardMarks = new Map()

/**
 * What a prompt says on a card: `words` for a screen reader, a short `label` drawn on the face only where the state has
 * no arrow or ring of its own (an attacker that still needs blockers), `hint` drawn on the card's foot only while it is
 * hovered or focused (why a hand card cannot be played), `line` for the preview of the card (the reason in a sentence,
 * which a touch screen reaches), `usable` for the abilities (`abilityKey`) the preview marks as available now, and `cue`
 * for the card a click flow waits on. `ability` names the play of a hand card that cannot be cast now but has an ability
 * to use (`Cycling {2}`): its foot says so and its ring is the ability's. `blocked` marks a card that cannot be played
 * now: a press says `line` at the card and lights the object whose rule blocks it, when there is one. `key` is the
 * number key that chooses the card, drawn at its foot where there is a keyboard.
 */
export interface CardNote {
  label?: string
  hint?: string
  line?: string
  words: string
  usable?: readonly string[]
  cue?: 'active'
  ability?: string
  blocked?: Blocker
  key?: string
}

/** What blocks a card: the object whose rule forbids it (a permanent, a spell, an emblem) and its name, when known. */
export interface Blocker {
  source?: ObjectId
  name?: string
}

/** The note of every card a prompt writes on, such as "Needs 2 more" on a menace attacker. */
export type CardNotes = ReadonlyMap<ObjectId, CardNote>

/** A map with no notes. */
export const NO_NOTES: CardNotes = new Map()

const sameNote = (a: CardNote, b: CardNote): boolean =>
  a.label === b.label &&
  a.hint === b.hint &&
  a.line === b.line &&
  a.words === b.words &&
  a.cue === b.cue &&
  a.key === b.key &&
  a.ability === b.ability &&
  (a.blocked === undefined) === (b.blocked === undefined) &&
  a.blocked?.source === b.blocked?.source &&
  a.blocked?.name === b.blocked?.name &&
  (a.usable ?? []).join() === (b.usable ?? []).join()

/** Every card of `own` dimmed, then the `legal` ones legal and the `selected` ones selected (they may lie outside `own`). */
export function markCards(
  own: readonly ObjectId[],
  legal: Iterable<ObjectId>,
  selected: Iterable<ObjectId> = [],
): CardMarks {
  const marks = new Map<ObjectId, Highlight>()
  for (const id of own) marks.set(id, 'dimmed')
  for (const id of legal) marks.set(id, 'legal')
  for (const id of selected) marks.set(id, 'selected')
  return marks
}

/** The marks and notes a decision opens with, worked out from the store before its prompt draws (`opening.ts`). */
export interface Opening {
  marks: CardMarks
  notes: CardNotes
  toggles: boolean
  /** The marked cards that stay in a pile with their equals; left out, each is drawn alone. */
  piles?: Piles
}

/** What a prompt tells the cards. Read it through `useCardMark`, write it through `useCardMarks`. */
export interface MarksStore {
  /** The mark of one card, or undefined. */
  markOf(id: ObjectId): Highlight | undefined
  /** True when marked cards are toggles (a selection), false when a click acts at once. */
  toggles(): boolean
  /** Calls `listener` when the mark of `id` changes, or when `toggles` does. */
  subscribe(id: ObjectId, listener: () => void): () => void
  /** Replaces every mark and the click handler; only cards whose mark changed are notified. */
  publish(marks: CardMarks, onSelect: CardSelect | undefined, toggles: boolean, piles?: Piles): void
  /** The piles marked cards stand in. */
  piles(): Piles
  /** Calls `listener` when the piles change. */
  subscribePiles(listener: () => void): () => void
  /** Removes every mark; given `onSelect`, only while the marks are the ones published with it. */
  clear(onSelect?: CardSelect): void
  /** The note written on one card, or undefined. */
  noteOf(id: ObjectId): CardNote | undefined
  /** Replaces every note, written by `owner` when given; only cards whose note changed are notified. */
  publishNotes(notes: CardNotes, owner?: string): void
  /** Removes every note; given `owner`, only while the notes are the ones it wrote. */
  clearNotes(owner?: string): void
  /**
   * Puts the marks and notes a decision opens with, written by no prompt: its prompt publishing the same tells no card,
   * and the prompt before it takes none of them away as it leaves. A press before the prompt is there (its code still
   * loads) is kept: the card shows it at once, and the prompt gets it as it comes.
   */
  open(opening: Opening): void
  /** Whether a prompt writes the marks now. */
  taken(): boolean
  /** A click or key press on a marked card or pile, with the element it was on; goes to the published handler. */
  select: CardSelect
  /** True when a drop of the card on the table plays it: a land to play or a spell to cast, never an ability. */
  drops(id: ObjectId): boolean
  /** Replaces the cards a drop plays and what the drop does. */
  publishDrops(ids: ReadonlySet<ObjectId>, onDrop: CardSelect | undefined): void
  /** A card dropped on the table, with its element in the hand; goes to the published drop handler if it `drops`. */
  drop(id: ObjectId, from?: HTMLElement): void
}

const NO_DROPS: ReadonlySet<ObjectId> = new Set()

/** A store with no marks. */
export function createMarksStore(): MarksStore {
  let marks: CardMarks = NO_MARKS
  let handler: CardSelect | undefined
  let toggling = false
  let notes: CardNotes = NO_NOTES
  let droppable: ReadonlySet<ObjectId> = NO_DROPS
  let dropper: CardSelect | undefined
  let writer: string | undefined
  /** Whether a decision has opened whose prompt has not taken its marks over yet. */
  let waiting = false
  /** The cards pressed meanwhile, in their order. */
  let early: readonly (readonly ObjectId[])[] = []
  let piles: Piles = NO_PILES
  const pileListeners = new Set<() => void>()
  const listeners = new Map<ObjectId, Set<() => void>>()
  const notify = (ids: Iterable<ObjectId>): void => {
    for (const id of ids) for (const listener of [...(listeners.get(id) ?? [])]) listener()
  }
  const replace = (next: CardMarks, nextToggles: boolean): void => {
    const before = marks
    const flipped = nextToggles !== toggling
    marks = next
    toggling = nextToggles
    if (flipped) {
      // Only a marked card reads differently as a toggle, so a table of hundreds of cards is not redrawn for it.
      notify(new Set([...before.keys(), ...next.keys()]))
      return
    }
    const changed: ObjectId[] = []
    for (const [id, mark] of next) if (before.get(id) !== mark) changed.push(id)
    for (const id of before.keys()) if (!next.has(id)) changed.push(id)
    notify(changed)
  }
  const replacePiles = (next: Piles): void => {
    if (next === piles) return
    piles = next
    for (const listener of [...pileListeners]) listener()
  }
  const replaceNotes = (next: CardNotes): void => {
    const before = notes
    // A note that reads the same keeps its object, so a card's snapshot stays the same value.
    const kept = new Map<ObjectId, CardNote>()
    const changed: ObjectId[] = []
    for (const [id, note] of next) {
      const old = before.get(id)
      if (old !== undefined && sameNote(old, note)) kept.set(id, old)
      else {
        kept.set(id, note)
        changed.push(id)
      }
    }
    for (const id of before.keys()) if (!next.has(id)) changed.push(id)
    notes = kept
    notify(changed)
  }
  /** A press the prompt is not there for yet: a second one on the same card takes the first back, as it would then. */
  const keep = (id: ObjectId, pile: readonly ObjectId[]): void => {
    const mark = marks.get(id)
    if (mark !== 'legal' && mark !== 'selected') return
    early = early.some((kept) => kept[0] === id)
      ? early.filter((kept) => kept[0] !== id)
      : [...early, [id, ...pile.filter((other) => other !== id)]]
    if (!toggling) return
    const next = new Map(marks)
    for (const one of [id, ...pile]) next.set(one, mark === 'legal' ? 'selected' : 'legal')
    replace(next, true)
  }
  /** Gives the prompt that took the marks over the presses kept for it, each after it drew the one before. */
  const catchUp = (onSelect: CardSelect): void => {
    const kept = early
    early = []
    queueMicrotask(() => {
      for (const pile of kept) {
        const [id] = pile
        const mark = id === undefined ? undefined : marks.get(id)
        if (handler !== onSelect) return
        if (id === undefined || (mark !== 'legal' && mark !== 'selected')) continue
        flushSync(() => (pile.length > 1 ? onSelect(id, undefined, pile) : onSelect(id)))
      }
    })
  }
  return {
    markOf: (id) => marks.get(id),
    toggles: () => toggling,
    subscribe(id, listener) {
      let set = listeners.get(id)
      if (set === undefined) {
        set = new Set()
        listeners.set(id, set)
      }
      set.add(listener)
      return () => {
        set.delete(listener)
        if (set.size === 0) listeners.delete(id)
      }
    },
    piles: () => piles,
    subscribePiles(listener) {
      pileListeners.add(listener)
      return () => pileListeners.delete(listener)
    },
    publish(next, onSelect, toggles, nextPiles = NO_PILES) {
      handler = onSelect
      waiting = false
      replacePiles(nextPiles)
      replace(next, toggles)
      if (onSelect !== undefined && early.length > 0) catchUp(onSelect)
    },
    clear(onSelect) {
      if (onSelect !== undefined && onSelect !== handler) return
      handler = undefined
      waiting = false
      early = []
      replacePiles(NO_PILES)
      replace(NO_MARKS, false)
    },
    select(id, from, pile) {
      if (handler !== undefined) {
        if (pile === undefined) handler(id, from)
        else handler(id, from, pile)
      } else if (waiting) keep(id, pile ?? [id])
    },
    drops: (id) => dropper !== undefined && droppable.has(id),
    publishDrops(ids, onDrop) {
      droppable = ids
      dropper = onDrop
    },
    drop(id, from) {
      if (droppable.has(id)) dropper?.(id, from)
    },
    noteOf: (id) => notes.get(id),
    publishNotes(next, owner) {
      writer = owner
      replaceNotes(next)
    },
    clearNotes(owner) {
      if (owner !== undefined && owner !== writer) return
      writer = undefined
      replaceNotes(NO_NOTES)
    },
    taken: () => handler !== undefined,
    open(opening) {
      handler = undefined
      writer = undefined
      waiting = true
      early = []
      replacePiles(opening.piles ?? NO_PILES)
      replace(opening.marks, opening.toggles)
      replaceNotes(opening.notes)
    },
  }
}

/** Cards outside a table share this one, which nothing publishes to. */
export const MarksContext = createContext<MarksStore>(createMarksStore())

/** The marks store of the table around the caller. */
export function useMarksStore(): MarksStore {
  return useContext(MarksContext)
}

/** What the active prompt says about one card: its mark, whether marked cards are toggles, and its note. */
export function useCardMark(id: ObjectId): {
  highlight: Highlight | undefined
  toggles: boolean
  note: CardNote | undefined
} {
  const store = useMarksStore()
  const subscribe = useCallback((listener: () => void) => store.subscribe(id, listener), [store, id])
  const highlight = useSyncExternalStore(subscribe, () => store.markOf(id))
  const toggles = useSyncExternalStore(subscribe, store.toggles)
  const note = useSyncExternalStore(subscribe, () => store.noteOf(id))
  return { highlight, toggles, note }
}

/** Options of `useCardMarks`. */
export interface CardMarksOptions {
  /** Marked cards are toggles that read as pressed or not (a selection); the default is a click that acts at once. */
  toggles?: boolean
  /** Marked cards that stay in a pile with their equals (memoised); left out, each is drawn alone. */
  piles?: Piles
}

/**
 * Marks cards for as long as the calling prompt is on screen. `marks` should be memoised (a new map every render is
 * harmless but wasteful); `onSelect` is called with the id of a legal or selected card that is clicked or activated
 * by keyboard, and it may change every render.
 */
export function useCardMarks(
  marks: CardMarks,
  onSelect?: CardSelect,
  { toggles = false, piles = NO_PILES }: CardMarksOptions = {},
): void {
  const store = useMarksStore()
  const latest = useRef(onSelect)
  // Layout effects, so a card is never drawn once with the previous prompt's marks.
  useLayoutEffect(() => {
    latest.current = onSelect
  })
  const forward = useCallback<CardSelect>((id, from, pile) => latest.current?.(id, from, pile), [])
  useLayoutEffect(() => {
    store.publish(marks, forward, toggles, piles)
  }, [store, marks, forward, toggles, piles])
  // Only its own marks: the next decision may have opened with marks of its own already (`opening.ts`).
  useLayoutEffect(() => () => store.clear(forward), [store, forward])
}

/**
 * Says which cards a drop on the table plays for as long as the calling prompt is on screen (`handDrag.ts`): `ids`
 * (memoised) are the cards to play as a land or cast, and `onDrop` plays one; it may change every render.
 */
export function useCardDrops(ids: ReadonlySet<ObjectId>, onDrop: CardSelect): void {
  const store = useMarksStore()
  const latest = useRef(onDrop)
  useLayoutEffect(() => {
    latest.current = onDrop
  })
  const forward = useCallback<CardSelect>((id, from) => latest.current(id, from), [])
  useLayoutEffect(() => {
    store.publishDrops(ids, forward)
  }, [store, ids, forward])
  useLayoutEffect(() => () => store.publishDrops(NO_DROPS, undefined), [store])
}

/**
 * Writes a note on cards for as long as the calling prompt is on screen (a declared attacker says whom it attacks,
 * a blocker whom it blocks). Notes only inform: they are not clickable and do not change a card's mark.
 */
export function useCardNotes(notes: CardNotes): void {
  const store = useMarksStore()
  const owner = useId()
  useLayoutEffect(() => {
    store.publishNotes(notes, owner)
  }, [store, notes, owner])
  useLayoutEffect(() => () => store.clearNotes(owner), [store, owner])
}

/** True while the prompt picks among `ids`: its marked cards are toggles and one of `ids` is on offer or chosen. */
export function usePickAmong(ids: readonly ObjectId[]): boolean {
  const store = useMarksStore()
  const subscribe = useCallback(
    (listener: () => void) => {
      const stops = ids.map((id) => store.subscribe(id, listener))
      return () => stops.forEach((stop) => stop())
    },
    [store, ids],
  )
  return useSyncExternalStore(
    subscribe,
    () =>
      store.toggles() &&
      ids.some((id) => {
        const mark = store.markOf(id)
        return mark === 'legal' || mark === 'selected'
      }),
  )
}

/** The cards of `ids` the active prompt marks legal, so a list can put them first; none while marks are a selection. */
export function useLegalIds(ids: readonly ObjectId[]): ReadonlySet<ObjectId> {
  const store = useMarksStore()
  const subscribe = useCallback(
    (listener: () => void) => {
      const stops = ids.map((id) => store.subscribe(id, listener))
      return () => stops.forEach((stop) => stop())
    },
    [store, ids],
  )
  const legal = useSyncExternalStore(subscribe, () =>
    ids.filter((id) => ['legal', 'selected'].includes(store.markOf(id) ?? '')).join(),
  )
  return useMemo(() => new Set(legal === '' ? [] : legal.split(',').map(Number)), [legal])
}

/**
 * How many of `ids` the prompt marks legal for a click that acts at once (a play or an ability, not a pick among
 * choices): a zone's chip says so without the list being opened. Every pick counts none.
 */
export function useLegalCount(ids: readonly ObjectId[]): number {
  const store = useMarksStore()
  const subscribe = useCallback(
    (listener: () => void) => {
      const stops = ids.map((id) => store.subscribe(id, listener))
      return () => stops.forEach((stop) => stop())
    },
    [store, ids],
  )
  return useSyncExternalStore(subscribe, () =>
    store.toggles() ? 0 : ids.filter((id) => store.markOf(id) === 'legal').length,
  )
}
