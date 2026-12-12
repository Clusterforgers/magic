// Goal: a crash report carries the route pattern, build and screen but never a query, token or cookie, is cut to its caps, and repeats or floods are not sent.
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  buildReport,
  CLIENT_ERRORS_PATH,
  MAX_REPORTS_PER_PAGE,
  noteScreen,
  reportClientError,
  resetClientErrors,
  safePath,
  setRouteSource,
} from './clientErrors'

afterEach(resetClientErrors)

function sender() {
  return vi.fn<typeof fetch>(() => Promise.resolve(new Response(null, { status: 204 })))
}

describe('client error reports', () => {
  it.each([
    ['/game/abc?seat=1&token=secret', '/game/abc'],
    ['/delves/7#token=secret', '/delves/7'],
    ['/join/ABCD-1234', '/join/$code'],
    ['/tournaments/join/XYZ', '/tournaments/join/$code'],
  ])('keeps %s as %s', (path, safe) => {
    expect(safePath(path)).toBe(safe)
  })

  it('names the route pattern and the screen, cut to length', () => {
    setRouteSource(() => '/game/$gameId')
    noteScreen('table boss 4 seats')
    const report = buildReport(new Error('x'.repeat(2000)), 's'.repeat(9000), true)
    expect(report.path).toBe('/game/$gameId')
    expect(report.mode).toMatch(/^table boss 4 seats \d+x\d+$/)
    expect(report.message.length).toBe(500)
    expect(report.component_stack?.length).toBe(4000)
    expect(report.build).toBe('dev')
    expect(report.caught).toBe(true)
  })

  it('posts JSON without cookies and sends each error once', () => {
    const send = sender()
    const error = new Error('Minified React error #185')
    reportClientError(error, { componentStack: 'at GameTable' }, false, send)
    reportClientError(error, { componentStack: 'at GameTable' }, false, send)
    expect(send).toHaveBeenCalledTimes(1)
    const [url, init] = send.mock.calls[0] ?? []
    expect(url).toBe(CLIENT_ERRORS_PATH)
    expect(init).toMatchObject({ method: 'POST', credentials: 'omit', keepalive: true })
    const body = JSON.parse(String(init?.body)) as Record<string, unknown>
    expect(body).toMatchObject({
      message: 'Error: Minified React error #185',
      component_stack: 'at GameTable',
    })
    expect(Object.keys(body).sort()).toEqual([
      'build',
      'caught',
      'component_stack',
      'message',
      'mode',
      'path',
    ])
  })

  it('sends at most its budget per page and never throws', () => {
    const send = sender()
    for (let n = 0; n < 20; n += 1) reportClientError(new Error(`e${n}`), {}, true, send)
    expect(send).toHaveBeenCalledTimes(MAX_REPORTS_PER_PAGE)
    const broken = vi.fn<typeof fetch>(() => {
      throw new Error('offline')
    })
    resetClientErrors()
    expect(() => reportClientError(new Error('again'), {}, true, broken)).not.toThrow()
  })
})
