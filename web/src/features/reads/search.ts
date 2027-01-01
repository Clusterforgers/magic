/** The address of the review screen: what it reads from its parameters. */
import type { ReviewTarget } from '@/lib/toRead'

/** The address parameters of `/review`; none is the account's share of the week. */
export interface ReadSearch {
  /** A stored deck of the account. */
  deck?: string
  /** A precon by code. */
  precon?: string
  /** The cards of the account's own decks. */
  mine?: true
  /** Every card waiting for a first read. */
  all?: true
}

/** The address parameters of `/review`, read leniently: a deck id, a precon code, `mine=true` or `all=true`, in that order. */
export function parseReadSearch(search: Record<string, unknown>): ReadSearch {
  const text = (value: unknown): string | undefined =>
    typeof value === 'string' && value.trim() !== '' ? value.trim() : undefined
  const deck = text(search.deck)
  const precon = deck === undefined ? text(search.precon) : undefined
  // The router reads `?mine=true` as a boolean; a hand-typed `?mine=1` is a number.
  const flag = (value: unknown): boolean => value === true || value === 'true' || value === 1 || value === '1'
  const mine = deck === undefined && precon === undefined && flag(search.mine) ? true : undefined
  const all = deck === undefined && precon === undefined && !mine && flag(search.all) ? true : undefined
  return { deck, precon, mine, all }
}

/** The cards the review screen reads from its address, or null for every card waiting for a first read. */
export function targetOf(search: ReadSearch): ReviewTarget | null {
  if (search.deck !== undefined) return { deck: search.deck }
  if (search.precon !== undefined) return { precon: search.precon }
  if (search.mine === true) return { mine: true }
  return search.all === true ? null : { share: true }
}
