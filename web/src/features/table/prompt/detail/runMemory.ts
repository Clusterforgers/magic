/**
 * What this seat answered to the triggers of the run it is in, so the column's done rows say the outcome ("Yes · Draw a
 * card"). One run at a time: an answer for another run forgets the last.
 */
import type { Answer, ObjectId, PlayerId } from '@/protocol/generated'

let run: number | null = null
let outcomes = new Map<number, string>()

/** Remembers `words` as the outcome of the trigger at `place` (from 1) of run `id`. */
export function rememberOutcome(id: number, place: number, words: string): void {
  if (run !== id) {
    run = id
    outcomes = new Map()
  }
  outcomes.set(place, words)
}

/** The outcome remembered for the trigger at `place` (from 1) of run `id`. */
export function outcomeOf(id: number, place: number): string | undefined {
  return run === id ? outcomes.get(place) : undefined
}

/**
 * What an answer that chose targets or cards chose, by name ("Centaur Courser, Bo"; "None" for nothing); undefined for
 * any other answer and where a name is not known.
 */
export function chosenWords(
  answer: Answer,
  nameOf: (id: ObjectId) => string | undefined,
  seatName: (seat: PlayerId) => string,
): string | undefined {
  if (typeof answer !== 'object') return undefined
  const names =
    'ChooseCards' in answer
      ? answer.ChooseCards.map(nameOf)
      : 'ChooseTargets' in answer &&
          typeof answer.ChooseTargets === 'object' &&
          'Targets' in answer.ChooseTargets
        ? answer.ChooseTargets.Targets.map((target) =>
            'Player' in target ? seatName(target.Player) : nameOf(target.Object.id),
          )
        : undefined
  if (names === undefined || names.includes(undefined)) return undefined
  return names.length === 0 ? 'None' : names.join(', ')
}

/** Forgets every outcome (tests). */
export function forgetOutcomes(): void {
  run = null
  outcomes = new Map()
}
