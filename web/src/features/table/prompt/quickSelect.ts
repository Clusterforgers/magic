/** The quick selection buttons of a prompt that picks several objects: what each adds; only the ones that can be pressed. */

/** The buttons, in the order they are drawn. */
export type QuickKind = 'all' | 'owned' | 'allied' | 'none'

/** One button: its words and the choice it makes. */
export interface QuickButton<T> {
  kind: QuickKind
  label: string
  next: readonly T[]
}

/** What the buttons are worked out from. */
export interface QuickInput<T> {
  /** Every legal choice, in the order the prompt offers them. */
  legal: readonly T[]
  /** The choice so far, in the order it was made. */
  chosen: readonly T[]
  /** The most the prompt takes. */
  max: number
  /** Whether two choices are the same one. */
  same(a: T, b: T): boolean
  /** The seat that controls a choice (a player stands for themself), or null for none. */
  seatOf(choice: T): number | null
  /** The viewer's seat. */
  me: number | null
  /** The viewer's teammates, without the viewer; empty outside a team mode. */
  allies: readonly number[]
  /** Whether a whole choice keeps the rules of the prompt besides its most (a total, one per name). */
  fits?: (next: readonly T[]) => boolean
}

/** The words of each button. */
export const QUICK_LABELS: Record<QuickKind, string> = {
  all: 'Select all',
  owned: 'Select all owned',
  allied: 'Select all allied',
  none: 'Unselect all',
}

/** `chosen` with every choice of `group` it lacks added at the end, in the order of `group`. */
function added<T>(chosen: readonly T[], group: readonly T[], same: (a: T, b: T) => boolean): readonly T[] {
  const extra = group.filter((choice) => !chosen.some((picked) => same(picked, choice)))
  return extra.length === 0 ? chosen : [...chosen, ...extra]
}

/** What the quick buttons of a prompt are, and whether their row stands at all. */
export interface QuickRow<T> {
  /** Some button can be pressed at some point of the choice: the row keeps its place, also while it holds none. */
  stands: boolean
  buttons: readonly QuickButton<T>[]
}

/**
 * The quick buttons that can be pressed now. "Select all owned" shows when the viewer controls some but not all of the
 * legal choices, "Select all allied" only in a team mode when a teammate does; each adds its group to the choice so far
 * and is left out while that would pass the most or a rule of the prompt or adds nothing. "Unselect all" empties the
 * choice. There is no row for a choice of one, and none where no group can be chosen whole.
 */
export function quickButtons<T>(input: QuickInput<T>): QuickRow<T> {
  const { legal, chosen, max, same, seatOf, me, allies, fits } = input
  if (max < 2 || legal.length < 2) return { stands: false, buttons: [] }
  const groups: [QuickKind, readonly T[]][] = [['all', legal]]
  const owned = legal.filter((choice) => me !== null && seatOf(choice) === me)
  if (owned.length > 1 && owned.length < legal.length) groups.push(['owned', owned])
  const allied = legal.filter((choice) => {
    const seat = seatOf(choice)
    return seat !== null && seat !== me && allies.includes(seat)
  })
  if (allied.length > 1 && allied.length < legal.length) groups.push(['allied', allied])
  const allowed = (next: readonly T[]): boolean => next.length <= max && (fits?.(next) ?? true)
  if (!groups.some(([, group]) => allowed(group))) return { stands: false, buttons: [] }
  const buttons = groups.flatMap(([kind, group]): QuickButton<T>[] => {
    const next = added(chosen, group, same)
    return next === chosen || !allowed(next) ? [] : [{ kind, label: QUICK_LABELS[kind], next }]
  })
  if (chosen.length > 0) buttons.push({ kind: 'none', label: QUICK_LABELS.none, next: [] })
  return { stands: true, buttons }
}
