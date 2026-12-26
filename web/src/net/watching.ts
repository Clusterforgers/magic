/**
 * The account's "Spectators see my hand" (`/api/me/watching`, docs/watching.md): what each new game of it starts with.
 * The body is the generated `WatchingSetting`, checked at runtime. Every request carries the session cookie.
 */
import type { WatchingSetting } from '@/protocol/generated'
import type { Fetch } from './api'
import { isFlag, isRecord } from './check'

/** The calls; each rejects with an `Error` whose message says what happened. */
export interface WatchingApi {
  /** `GET /api/me/watching`: whether spectators see the account's hand in a new game. */
  shown(): Promise<boolean>
  /** `PUT /api/me/watching`; resolves with the choice as stored. */
  show(on: boolean): Promise<boolean>
}

/** Builds the client; call it once, or use the shared `watchingApi`. */
export function createWatchingApi(options: { fetch?: Fetch; baseUrl?: string } = {}): WatchingApi {
  async function call(init: RequestInit = {}): Promise<boolean> {
    const send: Fetch = options.fetch ?? ((target, request) => globalThis.fetch(target, request))
    let response: Response
    let body: unknown
    try {
      response = await send(`${options.baseUrl ?? ''}/api/me/watching`, { credentials: 'include', ...init })
      body = await response.json().catch(() => undefined)
    } catch {
      throw new Error('Could not reach the server.')
    }
    if (!response.ok) throw new Error(`The server answered with HTTP ${response.status}.`)
    if (!isRecord(body) || !isFlag(body.show_hand))
      throw new Error('The server sent an answer this page cannot read.')
    const setting: WatchingSetting = { show_hand: body.show_hand }
    return setting.show_hand
  }
  return {
    shown: () => call(),
    show: (on) =>
      call({
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ show_hand: on } satisfies WatchingSetting),
      }),
  }
}

/** The client for the page origin, using the global `fetch`. */
export const watchingApi: WatchingApi = createWatchingApi()
