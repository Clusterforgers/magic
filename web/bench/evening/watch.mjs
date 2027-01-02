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
  /** Notices and windows that come by themselves. */
  const NOTICES =
    '[data-slot="turn-banner"],[data-slot="phase-banner"],[data-slot="fall-banner"],[data-slot="fx-spotlight"],[data-slot="moment"],[data-slot="blocked-tell"],[data-slot="take-back-notice"],[data-slot="go-back-notice"],[data-slot="flash-notice"],[data-slot="working-notice"],[data-slot="table-notices"],[data-slot="spirit-moment"],[data-slot="card-overlay"],[data-slot="card-box"],[data-slot="choice-overlay"],[data-slot="decision-window"],[role="dialog"]'
  /** A change of place smaller than this share of the screen is no jump. */
  const MOVED = 0.01
  const nameOf = (node) => {
    const at = node?.closest?.('[data-slot],[data-region]')
    return at === null || at === undefined ? (node?.nodeName ?? '') : (at.dataset.slot ?? at.dataset.region)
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
  /** The notices that stand over the table now, each with how many cards and buttons lie under it. */
  const notices = () => {
    // A band that has faded out stays in the page and covers nothing.
    const shown = [...document.querySelectorAll(NOTICES)].filter(
      (one) =>
        one.getClientRects().length > 0 &&
        one.checkVisibility({ opacityProperty: true, visibilityProperty: true }),
    )
    return shown
      .map((one) => {
        const box = one.getBoundingClientRect()
        const covered = [...document.querySelectorAll('button')].filter((button) => {
          if (one.contains(button) || button.contains(one)) return false
          const { left, top, width, height } = button.getBoundingClientRect()
          const [x, y] = [left + width / 2, top + height / 2]
          return width > 0 && x > box.left && x < box.right && y > box.top && y < box.bottom
        })
        // The picture of the player's own cast is told apart: it says what they have just done.
        return `${one.dataset.own === undefined ? '' : 'own '}${one.dataset.slot} over ${covered.length}`
      })
      .join(' | ')
  }
  const focused = () => {
    const at = document.activeElement
    if (at === null || at === document.body) return ''
    return `${at.tagName.toLowerCase()} ${(at.getAttribute('aria-label') ?? at.textContent).trim().slice(0, 40)}`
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
      notices: notices(),
      focus: focused(),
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
  // What moved without a press: a list that scrolled by itself, and parts of the page that changed their place.
  let scrolledAt = 0
  addEventListener(
    'scroll',
    (event) => {
      const sincePress = Date.now() - pressedAt
      if (Date.now() - scrolledAt > 500)
        kept.push({ t: Date.now(), key: 'scrolled', is: event.target.dataset?.slot ?? '', sincePress })
      scrolledAt = Date.now()
    },
    true,
  )
  new PerformanceObserver((list) => {
    for (const { value, sources } of list.getEntries())
      if (value > MOVED)
        kept.push({
          t: Date.now(),
          key: 'moved',
          is: [...new Set(sources.map(({ node }) => nameOf(node)))].slice(0, 4).join(' | '),
          value,
          sincePress: Date.now() - pressedAt,
        })
  }).observe({ type: 'layout-shift', buffered: true })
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
