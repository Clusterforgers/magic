/** The marks and notes of the priority prompt (`kinds/Priority.tsx`), pure, so a priority decision opens with them. */
import type { PlayState } from '@/play/store'
import type {
  ManaOption,
  ObjectId,
  ObjectView,
  PlayerId,
  PriorityOptions,
  StateView,
} from '@/protocol/generated'
import { handNotes, inactiveNotes } from '../handReason'
import { abilityOnlyCues, abilityPlays, activationNotes, mergeNotes, withAbilityCues } from './activations'
import type { Activations } from './activations'
import { undoableSources, undoNotes } from './manaUndo'
import { markCards, NO_NOTES } from './marks'
import type { CardMarks, CardNotes, Opening } from './marks'
import { ownCardIds } from './ownCards'
import { manaByPermanent } from './priorityText'

/**
 * The seat's own cards dimmed, then legal what it may play, cast, tap for mana, activate or untap again (`undoable`),
 * and the mana source being chosen (`choosing`) selected.
 */
export function priorityMarks(
  own: readonly ObjectId[],
  options: PriorityOptions,
  mana: ReadonlyMap<ObjectId, readonly ManaOption[]>,
  abilities: Activations,
  undoable: readonly ObjectId[],
  choosing?: ObjectId,
): CardMarks {
  return markCards(
    own,
    [...options.playable_lands, ...options.castable, ...mana.keys(), ...abilities.keys(), ...undoable],
    choosing === undefined ? [] : [choosing],
  )
}

/**
 * Why a card cannot be played now, what its abilities offer, the ability a hand card that cannot be cast still has to
 * use (cycling when the spell is too dear) and what pressing a source tapped just now undoes.
 */
export function priorityNotes(
  view: StateView | null,
  objectsById: Readonly<Record<ObjectId, ObjectView>>,
  options: PriorityOptions,
  abilities: Activations,
  seat: PlayerId | null,
): CardNotes {
  const hand = view === null ? NO_NOTES : handNotes(view, objectsById, options)
  const merged = mergeNotes(
    new Map([...inactiveNotes(objectsById, options), ...hand]),
    activationNotes(abilities),
  )
  const cued = withAbilityCues(merged, abilityOnlyCues(abilities, options, objectsById, seat))
  return new Map([...cued, ...undoNotes(options.undo_mana, objectsById)])
}

/** The marks and notes a priority decision opens with, before a mana source is chosen. */
export function priorityOpening(options: PriorityOptions, state: PlayState): Opening {
  const abilities = abilityPlays(options, state.objectsById, state.seat)
  const mana = manaByPermanent(options.mana_abilities)
  return {
    marks: priorityMarks(ownCardIds(state), options, mana, abilities, undoableSources(options.undo_mana)),
    notes: priorityNotes(state.view, state.objectsById, options, abilities, state.seat),
    toggles: false,
  }
}
