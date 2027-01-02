/** What runs in the browser while a long game is counted: slow frames, presses, what moves by itself, and questions that wait. */

/** Installed before the page's scripts; it reads little, since it is slowed like the page. `window.__late` holds what it saw. */
export function lateWatch() {
  const late = { frames: [], presses: [], moves: [], scrolls: [], asked: [], began: 0 }
  window.__late = late
  // `Seated` drains the watch of an evening; nothing of it runs here.
  window.__evening = { take: () => [], socket: null }
  try {
    localStorage.setItem('table-tour', 'seen')
  } catch {
    // A page without storage keeps its tour.
  }
  const nameOf = (node) => {
    const at = node?.closest?.('[data-slot],[data-region],[data-area]')
    return at === null || at === undefined
      ? (node?.nodeName ?? '')
      : (at.dataset.slot ?? at.dataset.region ?? at.dataset.area)
  }
  let pressedAt = -Infinity
  /** What a press brought within this long belongs to it. */
  const OWN_MS = 700
  new PerformanceObserver((list) => {
    for (const one of list.getEntries())
      late.frames.push({
        at: one.startTime,
        ms: one.duration,
        render: one.renderStart === 0 ? 0 : one.startTime + one.duration - one.renderStart,
        layout: one.styleAndLayoutStart === 0 ? 0 : one.startTime + one.duration - one.styleAndLayoutStart,
        forced: one.scripts.reduce((sum, script) => sum + script.forcedStyleAndLayoutDuration, 0),
        scripts: one.scripts.map((script) => [script.invoker, Math.round(script.duration)]),
      })
  }).observe({ type: 'long-animation-frame', buffered: true })
  new PerformanceObserver((list) => {
    for (const { value, sources, startTime } of list.getEntries())
      if (startTime - pressedAt > OWN_MS)
        late.moves.push({
          at: startTime,
          value,
          what: [...new Set(sources.map(({ node }) => nameOf(node)))].slice(0, 4),
        })
  }).observe({ type: 'layout-shift', buffered: true })
  addEventListener(
    'scroll',
    (event) => {
      const now = performance.now()
      const last = late.scrolls.at(-1)
      if (now - pressedAt > OWN_MS && (last === undefined || now - last.at > 500))
        late.scrolls.push({ at: now, what: nameOf(event.target) })
    },
    true,
  )
  // A press ends with the first change of the page and the frame that shows it.
  let open = null
  const press = (event) => {
    pressedAt = event.timeStamp
    if (open !== null) late.presses.push(open)
    const on = event.target?.closest?.('button,a')
    open = {
      at: event.timeStamp,
      on: on?.dataset.objectId === undefined ? (on?.dataset.slot ?? nameOf(event.target)) : 'card',
      heard: performance.now() - event.timeStamp,
      changed: null,
      drawn: null,
    }
  }
  addEventListener('pointerdown', press, true)
  let shown = ''
  const start = () =>
    new MutationObserver(() => {
      const now = performance.now()
      if (open !== null && open.changed === null) {
        open.changed = now - open.at
        const mine = open
        requestAnimationFrame(() =>
          setTimeout(() => {
            mine.drawn = performance.now() - mine.at
          }),
        )
      }
      const id = document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') ?? ''
      if (id === shown) return
      shown = id
      const waiting = late.asked.findLast((one) => String(one.id) === id)
      if (waiting !== undefined && waiting.shown === null) waiting.shown = now - waiting.at
    }).observe(document.documentElement, { childList: true, subtree: true, attributes: true })
  if (document.documentElement) start()
  else document.addEventListener('readystatechange', start, { once: true })
  const Socket = window.WebSocket
  window.WebSocket = class extends Socket {
    constructor(...given) {
      super(...given)
      window.__evening.socket = this
      this.addEventListener('message', ({ data }) => {
        const found = /^\{"type":"Decision","id":(\d+)/u.exec(String(data).slice(0, 60))
        if (found !== null) late.asked.push({ id: Number(found[1]), at: performance.now(), shown: null })
      })
    }
  }
}
