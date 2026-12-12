import type { ClientErrorReport } from '@/protocol/generated'

/** Where crash reports go; the server logs them and keeps nothing. */
export const CLIENT_ERRORS_PATH = '/api/client-errors'
/** Reports one page load sends at most, so a crash that repeats cannot flood the server. */
export const MAX_REPORTS_PER_PAGE = 5
const MAX_MESSAGE = 500
const MAX_STACK = 4000
const MAX_FIELD = 120

/** The build tag the client was built with (`VITE_BUILD`), or `dev`. */
export const BUILD_TAG: string = (import.meta.env.VITE_BUILD as string | undefined) || 'dev'

let screen: string | null = null
let routeOf: () => string | null = () => null
const sent = new Set<string>()

/** Notes what is on screen (a table's mode and layout), so a report can say where it happened; `null` on leaving. */
export function noteScreen(hint: string | null): void {
  screen = hint
}

/** Tells the reporter how to read the route pattern (`/game/$gameId`) the page is on. */
export function setRouteSource(source: () => string | null): void {
  routeOf = source
}

/** The page's path with no query or fragment and with join codes masked, for when no route pattern is known. */
export function safePath(pathname: string): string {
  return (pathname.split(/[?#]/)[0] ?? '').replace(/\/join\/[^/]+/g, '/join/$code').slice(0, MAX_FIELD)
}

/** The report of `error` as it is sent: no query, tokens or account data, every field cut to its length. */
export function buildReport(
  error: unknown,
  componentStack: string | undefined,
  caught: boolean,
): ClientErrorReport {
  const message = error instanceof Error ? `${error.name}: ${error.message}` : String(error)
  let route: string | null = null
  try {
    route = routeOf()
  } catch {
    route = null
  }
  const size = typeof window === 'undefined' ? '' : `${window.innerWidth}x${window.innerHeight}`
  const mode = [screen, size].filter(Boolean).join(' ')
  return {
    message: message.slice(0, MAX_MESSAGE),
    component_stack: componentStack === undefined ? null : componentStack.slice(0, MAX_STACK),
    path: safePath(route ?? window.location.pathname),
    build: BUILD_TAG.slice(0, MAX_FIELD),
    mode: mode === '' ? null : mode.slice(0, MAX_FIELD),
    caught,
  }
}

/** Sends one crash report, once per distinct error and at most `MAX_REPORTS_PER_PAGE` per page load; never throws. */
export function reportClientError(
  error: unknown,
  info: { componentStack?: string },
  caught: boolean,
  send: typeof fetch = fetch,
): void {
  try {
    const report = buildReport(error, info.componentStack, caught)
    const key = `${report.message}|${report.component_stack ?? ''}`
    if (sent.has(key) || sent.size >= MAX_REPORTS_PER_PAGE) return
    sent.add(key)
    void send(CLIENT_ERRORS_PATH, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(report),
      credentials: 'omit',
      keepalive: true,
    }).catch(() => undefined)
  } catch {
    // Reporting a crash must never cause another.
  }
}

/** Forgets what was sent and on screen; for tests. */
export function resetClientErrors(): void {
  sent.clear()
  screen = null
  routeOf = () => null
}
