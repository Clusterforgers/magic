/**
 * Counters a cost removes from among several permanents, as the RemoveCounters prompt does it: a row for each kind on
 * each permanent takes none to all of its counters, and the rows add up to the total. Nothing is chosen at the start,
 * since every counter given up is a loss; at the total one more on a row comes off the row that gives most.
 */
import type { Answer, CountersOn, ObjectId } from '@/protocol/generated'
import { counterName } from '../cardModel'
import type { Division } from './divideText'

const sum = (numbers: readonly number[]): number => numbers.reduce((all, one) => all + one, 0)

/** The counters of a row in words: "3 +1/+1 counters", "1 stun counter". */
export function heldWords({ counter, count }: CountersOn): string {
  return `${count} ${counterName(counter)} ${count === 1 ? 'counter' : 'counters'}`
}

/** What a row says beside its name: what is there or, once some are taken, what stays of it. */
export function rowNote(row: CountersOn, taken: number): string {
  return taken === 0
    ? heldWords(row)
    : `keeps ${row.count - taken} of ${row.count} ${counterName(row.counter)}`
}

/** The most row `at` can give: all its counters, or the total. */
export function mostOf(from: readonly CountersOn[], at: number, total: number): number {
  return Math.min(from[at]?.count ?? 0, total)
}

/** `taken` with row `at` set to `wanted`: what is over the total then comes off the other row that gives most, the last of several. */
export function setTaken(
  from: readonly CountersOn[],
  taken: readonly number[],
  at: number,
  wanted: number,
  total: number,
): number[] {
  const current = taken[at] ?? 0
  const next = Number.isFinite(wanted)
    ? Math.min(mostOf(from, at, total), Math.max(0, Math.round(wanted)))
    : current
  const out = taken.map((one, index) => (index === at ? next : one))
  for (let over = sum(out) - total; over > 0; over -= 1) {
    let most = -1
    out.forEach((one, index) => {
      if (index !== at && one > 0 && (most < 0 || one >= (out[most] ?? 0))) most = index
    })
    if (most < 0) break
    out[most] = (out[most] ?? 0) - 1
  }
  return out
}

/** A press on the card `on` takes one more counter off it, as its plus button does, its next kind once one has no more; a card with none left to give gets them back. */
export function pressCard(
  from: readonly CountersOn[],
  taken: readonly number[],
  on: ObjectId,
  total: number,
): number[] {
  const rows = from.flatMap((row, at) => (row.on === on ? [at] : []))
  const free = rows.find((at) => (taken[at] ?? 0) < mostOf(from, at, total))
  if (free !== undefined && rows.reduce((all, at) => all + (taken[at] ?? 0), 0) < total) {
    return setTaken(from, taken, free, (taken[free] ?? 0) + 1, total)
  }
  return taken.map((one, at) => (rows.includes(at) ? 0 : one))
}

/** The row that gave one back between `before` and `after`, while another took one: at the total a counter moves. */
export function movedFrom(before: readonly number[], after: readonly number[]): number | null {
  if (!after.some((one, at) => one > (before[at] ?? 0))) return null
  const at = after.findIndex((one, index) => one < (before[index] ?? 0))
  return at < 0 ? null : at
}

/** The counters taken off each card of `from` that gives some. */
export function takenOff(from: readonly CountersOn[], taken: readonly number[]): Map<ObjectId, number> {
  const off = new Map<ObjectId, number>()
  from.forEach(({ on }, at) => {
    const one = taken[at] ?? 0
    if (one > 0) off.set(on, (off.get(on) ?? 0) + one)
  })
  return off
}

/** Whether `taken` pays the cost, and how many counters are still to choose. */
export function judgeTaken(total: number, taken: readonly number[]): Division {
  const left = total - sum(taken)
  if (left > 0) return { legal: false, left, status: `${left} more to choose.` }
  if (left < 0) return { legal: false, left, status: `${-left} too many.` }
  return { legal: true, left: 0, status: total === 1 ? 'Chosen.' : `All ${total} chosen.` }
}

/** What Confirm says: "Remove 3 counters". */
export function removeLabel(total: number): string {
  return total === 1 ? 'Remove 1 counter' : `Remove ${total} counters`
}

/** The counters in the order of the rows until the total is reached, as the server answers at zero. */
export function takenInOrder(from: readonly CountersOn[], total: number): number[] {
  let left = total
  return from.map(({ count }) => {
    const one = Math.min(count, left)
    left -= one
    return one
  })
}

/** The answer that removes `taken`, one number for each row. */
export function removedAnswer(taken: readonly number[]): Answer {
  return { RemoveCounters: { Removed: [...taken] } }
}
