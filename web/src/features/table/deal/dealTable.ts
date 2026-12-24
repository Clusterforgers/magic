import { seatLinkPath } from '@/lib/seatLink'

/** Marks this folder in a build, so a test can tell that no production bundle holds it. */
export const DEAL_MARKER = 'dev-deal-door'

/** A named flow as the dev table server lists it. */
export interface Flow {
  id: string
  play: string
}

/** A dealt game: its id and each seat's token. */
export interface Dealt {
  game: string
  seats: { seat: number; token: string }[]
}

async function ask<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, init)
  const body: unknown = await response.json().catch(() => null)
  if (response.ok) return body as T
  const said = (body as { error?: unknown } | null)?.error
  throw new Error(
    typeof said === 'string' ? said : `The dev table server does not answer (${response.status}).`,
  )
}

/** The named flows (`GET /dev-table/flows`). */
export const listFlows = (): Promise<Flow[]> => ask('/dev-table/flows')

/** Deals `table`: `{ flow: id }` or a whole description (`POST /dev-table`). */
export const dealTable = (table: unknown): Promise<Dealt> =>
  ask('/dev-table', {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-door': DEAL_MARKER },
    body: JSON.stringify(table),
  })

/** The link of `seat` at a dealt game, the first seat's when it has no such seat. */
export function linkOf(dealt: Dealt, seat: number): string {
  const held = dealt.seats.find((entry) => entry.seat === seat) ?? dealt.seats[0]
  return held === undefined ? '/' : seatLinkPath(dealt.game, held.seat, held.token)
}
