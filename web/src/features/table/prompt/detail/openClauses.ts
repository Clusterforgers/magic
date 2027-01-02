/**
 * The clauses of the asking card that a joint question still asks about. The prompt that holds the choices says them, and
 * every place that shows the card's words marks these alone: what is chosen is no longer asked.
 */
import { useEffect, useSyncExternalStore } from 'react'
import type { Asker } from './asking'

type Clause = readonly [number, number]

let open: readonly Clause[] | null = null
const listeners = new Set<() => void>()

/** Replaces the clauses still asked about; null while no joint question is on the table. */
export function publishOpenClauses(next: readonly Clause[] | null): void {
  if (open === next || (open !== null && next !== null && String(open) === String(next))) return
  open = next
  for (const listener of listeners) listener()
}

/** Says `clauses` while the prompt that calls it stands. */
export function useOpenClauses(clauses: readonly Clause[]): void {
  useEffect(() => publishOpenClauses(clauses), [clauses])
  useEffect(() => () => publishOpenClauses(null), [])
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

const read = (): readonly Clause[] | null => open

/** The clauses to mark in the words of `asker`, whose own clause is `clause`. */
export function useMarkedClauses(
  clause: Clause | undefined,
  also: Asker['also'] | undefined,
): readonly Clause[] {
  const still = useSyncExternalStore(subscribe, read, read)
  if (still !== null) return still
  return clause === undefined ? [] : [clause, ...(also ?? [])]
}
