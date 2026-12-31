/**
 * The card marks of this seat's decision, set in the store update that brings or ends it, so the table draws them in
 * the decision's own commit and not in a second one its prompt's layout effect sets off.
 */
import type { PendingDecision, PlayState, PlayStore } from '@/play/store'
import type { ObjectId, Target } from '@/protocol/generated'
import type { DecisionName } from '../turnText'
import { blockPilesOf, pilesOf } from './attackPiles'
import { boundsOf, distinctCards } from './cardsText'
import { overTotal } from './cardsTotal'
import { distinctTargets as attackTargets } from './combatText'
import { withBarredNotes } from './barredTargets'
import { markCards, NO_MARKS, NO_NOTES } from './marks'
import type { CardMarks, MarksStore, Opening } from './marks'
import { ownCardIds } from './ownCards'
import { ownDecision } from './ownDecision'
import { payOpening, tapped } from './payOpening'
import { priorityOpening } from './priorityMarks'
import { distinctTargets, fitsTotal } from './targetText'
import type { OptionsOf } from './types'

/** What an answered decision leaves: no marks and no notes. */
const NONE: Opening = { marks: NO_MARKS, notes: NO_NOTES, toggles: false }

/** Marks whose cards are toggles, as every pick's are. */
const picks = (marks: CardMarks): Opening => ({ marks, notes: NO_NOTES, toggles: true })

const objectsOf = (targets: readonly Target[]): ObjectId[] =>
  targets.flatMap((target) => ('Object' in target ? [target.Object.id] : []))

/** The kinds that mark cards as they open, each as its prompt marks them before a press. */
const OPENINGS: { [K in DecisionName]?: (options: OptionsOf<K>, state: PlayState) => Opening } = {
  Priority: priorityOpening,
  PayMana: (options, state) => {
    const { legal, activatable, paying } = payOpening(options)
    return picks(markCards(ownCardIds(state), [...legal, ...activatable], tapped(paying.spends)))
  },
  ChooseTargets: ({ legal, total, barred = [] }, state) => {
    const fitting = distinctTargets(legal).filter((target) =>
      fitsTotal(legal, total ?? undefined, [], target),
    )
    const out = objectsOf(barred.map(({ target }) => target))
    return {
      ...picks(markCards([...ownCardIds(state), ...out], objectsOf(fitting))),
      notes: withBarredNotes(NO_NOTES, barred),
    }
  },
  DivideAmount: ({ among }) => picks(markCards([], objectsOf(among))),
  RemoveCounters: ({ from }) => picks(markCards([], [...new Set(from.map((row) => row.on))])),
  DeclareAttackers: ({ attackers, required = [] }, state) => {
    const able = attackers.filter((option) => option.defenders.length > 0)
    const legal = able.map((option) => option.object)
    const defenders = attackTargets(able)
    const walkers =
      defenders.length > 1
        ? defenders.flatMap((target) => ('Planeswalker' in target ? [target.Planeswalker] : []))
        : []
    const attacking = required.filter((id) => legal.includes(id))
    return {
      ...picks(markCards(ownCardIds(state), [...walkers, ...legal], attacking)),
      piles: pilesOf(able, required, new Map()),
    }
  },
  DeclareBlockers: ({ blockers, required = [] }, state) => {
    const able = blockers.filter((option) => option.can_block.length > 0)
    const attacking = state.view?.combat.attackers.map((attacker) => attacker.object) ?? []
    return {
      ...picks(
        markCards(
          ownCardIds(state),
          able.map((option) => option.object),
        ),
      ),
      piles: blockPilesOf(blockers, attacking, { alone: new Set(required), choices: [] }),
    }
  },
  AssignDamage: ({ blockers }) => picks(markCards([], blockers)),
  Discard: ({ hand, count }, state) => picks(markCards(ownCardIds(state), count > 0 ? hand : [])),
  BottomCards: ({ hand, count }, state) => picks(markCards(ownCardIds(state), count > 0 ? hand : [])),
  ChooseCards: ({ from, min, max, total }, state) => {
    const cards = distinctCards(from)
    const shut = overTotal(cards, total, [])
    const open = boundsOf(min, max, cards.length).hi === 0 ? [] : cards.filter((id) => !shut.has(id))
    return picks(markCards(ownCardIds(state), open))
  },
}

/** The marks and notes `pending` opens with, worked out from its options and the table as its prompt does. */
export function openingOf(pending: PendingDecision, state: PlayState): Opening {
  const [entry] = Object.entries(pending.decision.kind)
  if (entry === undefined || !Object.hasOwn(OPENINGS, entry[0])) return NONE
  // The key names the kind of its options; a lookup by a runtime key cannot keep the pairing.
  const open = OPENINGS[entry[0] as DecisionName] as (options: unknown, state: PlayState) => Opening
  return open(entry[1], state)
}

/**
 * Keeps `marks` with this seat's decision in `store`: a new decision opens with its kind's marks (`openingOf`) and an
 * answered one leaves none, in the same store update. Its prompt then writes the marks a press changes
 * (`useCardMarks`), and the few an opening does not know. Returns the unsubscribe.
 */
export function followDecisions(marks: MarksStore, store: PlayStore): () => void {
  const now = store.getState()
  const first = ownDecision(now)
  let shown = first?.id ?? null
  // A table that opens in the middle of a question marks its cards too, unless its prompt was there first.
  if (first !== null && !marks.taken()) marks.open(openingOf(first, now))
  return store.subscribe((state) => {
    const pending = ownDecision(state)
    const id = pending?.id ?? null
    if (id === shown) return
    shown = id
    marks.open(pending === null ? NONE : openingOf(pending, state))
  })
}
