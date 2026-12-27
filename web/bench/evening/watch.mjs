/** What runs in the browser during an evening: what the screen says, when it changes and what stands under the pointer. */

/** Installed before the page's scripts: `window.__evening.take()` gives what changed since the last call. */
export function watch() {
  const kept = []
  let last = {}
  let pointer = null
  let pressedAt = 0
  try {
    localStorage.setItem('table-tour', 'seen')
  } catch {
    // A page without storage keeps its tour.
  }
  const text = (selector) => {
    const found = [...document.querySelectorAll(selector)].filter((one) => one.getClientRects().length > 0)
    return found.map((one) => one.textContent.trim()).join(' | ')
  }
  const under = () => {
    if (pointer === null) return null
    const at = document
      .elementFromPoint(pointer.x, pointer.y)
      ?.closest('button,a,input,select,[data-object-id]')
    if (at === null || at === undefined) return ''
    const id = at.dataset.objectId
    return id === undefined
      ? `button ${(at.getAttribute('aria-label') ?? at.textContent).trim().slice(0, 40)}`
      : `card ${id}`
  }
  const look = () => {
    const home = document.querySelector('[data-decision-id]')
    return {
      banner: text('[data-slot="banner"]'),
      status: text('[data-slot="strip-status"]'),
      ticker: text('[data-slot="turn-ticker-line"]'),
      ask: text('[data-decision] [data-slot="prompt-text"]'),
      decision: home?.getAttribute('data-decision-id') ?? '',
      primary: text('[data-region="controls"] [data-slot="primary-action"]'),
      second: text('[data-region="controls"] [data-slot="secondary-action"]'),
      windows: [
        ...document.querySelectorAll(
          '[role="dialog"],[data-slot="choice-overlay"],[data-slot="decision-window"]',
        ),
      ].length,
      over: document.querySelector('#over-title')?.textContent ?? '',
      under: under(),
    }
  }
  const tick = () => {
    const now = look()
    for (const key of Object.keys(now))
      if (now[key] !== last[key])
        kept.push({ t: Date.now(), key, was: last[key], is: now[key], sincePress: Date.now() - pressedAt })
    last = now
  }
  const moved = (event) => {
    pointer = { x: event.clientX, y: event.clientY }
  }
  addEventListener('pointermove', moved, true)
  addEventListener(
    'pointerdown',
    (event) => {
      moved(event)
      pressedAt = Date.now()
    },
    true,
  )
  addEventListener('DOMContentLoaded', () => setInterval(tick, 100))
  // The seat's own socket, for an answer the page gives no way to: the run goes on and the question is named.
  const Socket = window.WebSocket
  window.WebSocket = class extends Socket {
    constructor(...given) {
      super(...given)
      window.__evening.socket = this
    }
  }
  window.__evening = { take: () => kept.splice(0), socket: null }
}

/** Where the question, the lit cards and the answers stand now. */
export function places() {
  const boxOf = (element) => {
    const box = element?.getBoundingClientRect()
    return box === undefined || box.width === 0
      ? null
      : { x: Math.round(box.left + box.width / 2), y: Math.round(box.top + box.height / 2) }
  }
  const lit = [...document.querySelectorAll('button[data-object-id][data-highlight="legal"]')]
  const shown = [...document.querySelectorAll('[data-decision] [data-slot="prompt-text"]')].find(
    (one) => one.getClientRects().length > 0,
  )
  const page = document.documentElement
  return {
    question: boxOf(shown),
    asking: boxOf(document.querySelector('[data-asking]')),
    primary: boxOf(document.querySelector('[data-region="controls"] [data-slot="primary-action"]')),
    lit: lit.length,
    scrolls: page.scrollHeight > innerHeight + 1 || page.scrollWidth > innerWidth + 1,
  }
}
