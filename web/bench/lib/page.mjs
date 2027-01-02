/** What runs in the browser: finding a target as a player sees it, pressing it, and measuring what the press did. */

/** Installed before the page's own scripts: `window.__bench` watches windows, layout shifts and the first change after a press. */
export function instrument() {
  const OVERLAYS =
    '[role="dialog"],[role="alertdialog"],[role="menu"],[role="listbox"],[data-slot="choice-overlay"],[data-slot="decision-window"],[data-slot="decision-sheet"],[data-slot="ability-chooser"]'
  const bench = { opened: 0, shift: 0, slow: 0, pressedAt: null, changedAt: null, quietSince: 0 }
  window.__bench = bench
  try {
    localStorage.setItem('table-tour', 'seen')
  } catch {
    // A page without storage keeps its tour.
  }
  const shown = (element) => {
    const box = element.getBoundingClientRect()
    return box.width > 1 && box.height > 1 && getComputedStyle(element).visibility !== 'hidden'
  }
  let held = new Set()
  // A window inside a window (a dialog's content in its wrapper) is one window.
  const windows = () => {
    const all = [...document.querySelectorAll(OVERLAYS)].filter(shown)
    return new Set(all.filter((one) => !all.some((other) => other !== one && other.contains(one))))
  }
  const start = () => {
    held = windows()
    new MutationObserver(() => {
      const now = performance.now()
      bench.quietSince = now
      if (bench.pressedAt !== null && bench.changedAt === null) {
        bench.changedAt = -1
        requestAnimationFrame(() => {
          bench.changedAt = performance.now()
        })
      }
      const open = windows()
      for (const one of open) if (!held.has(one)) bench.opened += 1
      held = open
    }).observe(document.documentElement, {
      childList: true,
      subtree: true,
      attributes: true,
      characterData: true,
    })
  }
  if (document.documentElement) start()
  else document.addEventListener('readystatechange', start, { once: true })
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) bench.shift += entry.value
  }).observe({ type: 'layout-shift', buffered: true })
  // A long task holds the page for more than 50 ms: no frame is drawn while it runs.
  new PerformanceObserver((list) => {
    bench.slow += list.getEntries().length
  }).observe({ type: 'longtask' })
  const pressed = () => {
    bench.pressedAt = performance.now()
    bench.changedAt = null
  }
  addEventListener('click', pressed, true)
  addEventListener('keydown', pressed, true)
}

/**
 * Whether the keyboard is on `found`, and the arrow that leads there from where it is, when both stand in one group that
 * Tab enters once (the hand, a row of cards, a tab list): null where Tab goes on. `answer`: it matches `answers`.
 */
export function focused(found, answers) {
  const kind = { answer: found.matches(answers), card: found.dataset.objectId !== undefined }
  const at = document.activeElement
  const id = found.dataset.objectId
  if (at === found || (id !== undefined && at?.dataset?.objectId === id))
    return { ...kind, on: true, arrow: null }
  const lit = (one) =>
    one?.matches?.('[data-area] button:is([data-highlight="legal"], [data-highlight="selected"])') === true
  if (document.querySelector('[data-board-choice]') !== null && lit(at) && lit(found)) {
    // During a board choice the arrows go from one lit card to the next (`prompt/litArrows.ts`).
    const [from, to] = [at.getBoundingClientRect(), found.getBoundingClientRect()]
    const down = to.top + to.height / 2 - from.top - from.height / 2
    const way =
      Math.abs(down) > from.height / 2
        ? down > 0
          ? 'ArrowDown'
          : 'ArrowUp'
        : to.left > from.left
          ? 'ArrowRight'
          : 'ArrowLeft'
    kind.way = way
  }
  if (at === null || at === document.body || at.tabIndex < 0 || found.tabIndex >= 0)
    return { ...kind, on: false, arrow: null }
  let group = at.parentElement
  while (group !== null && !group.contains(found)) group = group.parentElement
  const inside = group?.querySelectorAll('a[href],button,input,[tabindex]') ?? []
  // One stop: nothing else in the group takes Tab.
  if ([...inside].some((one) => one !== at && one.tabIndex >= 0 && !one.disabled))
    return { ...kind, on: false, arrow: null }
  const [from, to] = [at.getBoundingClientRect(), found.getBoundingClientRect()]
  const beside = Math.abs(from.top - to.top) < from.height / 2
  const after = beside
    ? to.left > from.left
    : (at.compareDocumentPosition(found) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0
  return { ...kind, on: false, arrow: after ? 'ArrowRight' : 'ArrowLeft' }
}

/** The part of `element` a press reaches: a point in it, the exposed width and height, and whether it is whole. */
export function exposed(found) {
  // A board that flips rebuilds its cards between two looks: the same card is looked up again.
  const id = found.isConnected ? undefined : found.dataset.objectId
  const element = (id && document.querySelector(`button[data-object-id="${id}"]`)) || found
  const box = element.getBoundingClientRect()
  const N = 13
  const hits = []
  for (let row = 0; row < N; row += 1)
    for (let column = 0; column < N; column += 1) {
      const x = box.left + ((column + 0.5) * box.width) / N
      const y = box.top + ((row + 0.5) * box.height) / N
      if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) continue
      const top = document.elementFromPoint(x, y)
      if (
        top !== null &&
        (element === top || element.contains(top) || (top.closest('label')?.control ?? null) === element)
      )
        hits.push({ x, y, row, column })
    }
  if (hits.length === 0) return null
  const middle = {
    x: hits.reduce((sum, hit) => sum + hit.x, 0) / hits.length,
    y: hits.reduce((sum, hit) => sum + hit.y, 0) / hits.length,
  }
  const at = hits.reduce((best, hit) =>
    Math.hypot(hit.x - middle.x, hit.y - middle.y) < Math.hypot(best.x - middle.x, best.y - middle.y)
      ? hit
      : best,
  )
  const spanOf = (key) => new Set(hits.map((hit) => hit[key])).size / N
  // A page wider than a phone can stand shifted in it; a finger presses where the page is seen.
  const [left, top] = [globalThis.visualViewport?.offsetLeft ?? 0, globalThis.visualViewport?.offsetTop ?? 0]
  const [width, height] = [box.width * spanOf('column'), box.height * spanOf('row')]
  return {
    x: Math.round(at.x - left),
    y: Math.round(at.y - top),
    size: Math.round(Math.min(width, height)),
    box: [box.left - left, box.top - top, box.width, box.height].map(Math.round),
    covered: 1 - hits.length / (N * N),
  }
}

/** Scrolls `element` into its list and says whether anything had to scroll for it. */
export function broughtIn(element) {
  const place = () => {
    let sum = 0
    for (let one = element; one !== null; one = one.parentElement) sum += one.scrollTop + one.scrollLeft
    return sum
  }
  const before = place()
  element.scrollIntoView({ block: 'center', behavior: 'instant' })
  return Math.abs(place() - before) > 4
}

/**
 * What stands on the screen: the words outside cards and logs, the boxes of controls and regions, the small targets. A
 * target counts by the area a press reaches it in, which may stand out past what is drawn.
 */
export function survey() {
  const seen = (element) => {
    const box = element.getBoundingClientRect()
    if (box.width < 2 || box.height < 2 || box.right <= 0 || box.bottom <= 0) return null
    if (box.left >= innerWidth || box.top >= innerHeight) return null
    const style = getComputedStyle(element)
    return style.visibility === 'hidden' || Number(style.opacity) === 0 ? null : box
  }
  // A window over the page takes the press: what lies under it is no target until the window closes.
  const under = (element, box) => {
    const top = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
    const window = top?.closest('[role="dialog"],[role="alertdialog"],[data-slot="choice-host"]') ?? null
    return window !== null && !window.contains(element)
  }
  // The side of a control: its drawn box, or what answers to it around its middle where that is more.
  const sideOf = (element, box) => {
    const drawn = Math.min(box.width, box.height)
    const [x, y] = [box.left + box.width / 2, box.top + box.height / 2]
    const answers = (dx, dy) => {
      const top = document.elementFromPoint(x + dx, y + dy)
      return top !== null && element.contains(top)
    }
    if (drawn >= 44 || !answers(0, 0)) return Math.round(drawn)
    const reach = (dx, dy) => {
      let far = 0
      while (far < 44 && answers(dx * (far + 1), dy * (far + 1))) far += 1
      return far
    }
    const wide = Math.max(box.width, reach(-1, 0) + reach(1, 0) + 1)
    const high = Math.max(box.height, reach(0, -1) + reach(0, 1) + 1)
    return Math.round(Math.min(wide, high))
  }
  const words = {}
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  while (walker.nextNode()) {
    const text = walker.currentNode.textContent.trim()
    const parent = walker.currentNode.parentElement
    if (
      text === '' ||
      parent === null ||
      parent.closest('script,style,.sr-only,[data-object-id],[role="log"]')
    )
      continue
    if (seen(parent) === null) continue
    for (const word of text.split(/\s+/)) if (/[\p{L}\p{N}]/u.test(word)) words[word] = (words[word] ?? 0) + 1
  }
  const boxes = {}
  const small = []
  const controls =
    'button,a[href],input,select,textarea,[role="button"],[role="tab"],[role="radio"],[role="checkbox"]'
  for (const element of document.querySelectorAll(`${controls},[data-region],[data-object-id]`)) {
    const box = seen(element)
    if (box === null) continue
    const id = element.getAttribute('data-object-id')
    const region = element.getAttribute('data-region')
    const name = (element.getAttribute('aria-label') ?? element.textContent ?? '').trim().slice(0, 60)
    const key =
      region !== null ? `region ${region}` : id !== null ? `card ${id}` : `${element.tagName} ${name}`
    if (boxes[key] === undefined) boxes[key] = [box.left, box.top, box.width, box.height].map(Math.round)
    if (region === null && element.matches(controls) && !element.disabled && !under(element, box)) {
      const side = sideOf(element, box)
      if (side < 44) small.push([side, name || element.tagName])
    }
  }
  const home = document.querySelector('[data-decision-id]')
  return {
    words,
    boxes,
    small: small.sort((a, b) => a[0] - b[0]),
    decision: home?.getAttribute('data-decision-id') ?? null,
    kind: home?.getAttribute('data-decision') ?? null,
    scrolls: document.documentElement.scrollHeight > innerHeight + 1,
  }
}

/** The names of the buttons on the screen, for the word of a path that ends nowhere. */
export function buttons() {
  return [...document.querySelectorAll('button:not([data-object-id])')]
    .filter((one) => one.getClientRects().length > 0)
    .map(
      (one) =>
        (one.getAttribute('aria-label') ?? one.textContent).trim().slice(0, 40) +
        (one.disabled || one.ariaDisabled === 'true' ? ' (off)' : ''),
    )
    .join(' | ')
}

const CLOCK = /^\d+:\d\d$/

/** The words of `after` that `before` did not show; a clock that ticks says nothing new. */
export function newWords(before, after) {
  return Object.entries(after).reduce(
    (sum, [word, count]) => sum + (CLOCK.test(word) ? 0 : Math.max(0, count - (before[word] ?? 0))),
    0,
  )
}

/** How many boxes both surveys hold moved or grew by more than 4 px, and the furthest move. */
export function moved(before, after) {
  let count = 0
  let furthest = 0
  for (const [key, box] of Object.entries(after)) {
    const old = before[key]
    if (old === undefined) continue
    const far = Math.max(...box.map((value, index) => Math.abs(value - old[index])))
    if (far > 4) count += 1
    furthest = Math.max(furthest, far)
  }
  return { count, furthest }
}

const escaped = (text) => text.replace(/["\\]/g, '\\$&')

/**
 * The locator a step names. `hand Shock`, `card Hill Giant` (`@1` another seat's, `#2` the second), `pick Shock` (a card
 * offered in a window or panel), `player 1`, `button Yes|OK` (the first of these names that is there), `row text`,
 * `tab`, `link`, `field Label`, `option Label`, `css selector`.
 */
export function locate(page, target) {
  const [, kind, rest] = /^(\w+) (.*)$/.exec(target) ?? []
  const [, name, seat, nth] = /^(.*?)(?: @(\d+))?(?: #(\d+))?$/.exec(rest ?? '') ?? []
  const place = Number(nth ?? 1) - 1
  const labelled = `[aria-label^="${escaped(name)}"]`
  const roles = (role) => {
    const [first, ...others] = name.split('|').map((one) => {
      const exact = !one.endsWith('*')
      const words = exact ? one : one.slice(0, -1)
      return (seat === undefined ? page : page.locator(`[data-seat-area="${seat}"]`)).getByRole(role, {
        name: exact ? words : new RegExp(`^${words.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`),
        exact,
      })
    })
    return others.reduce((all, one) => all.or(one), first)
  }
  switch (kind) {
    case 'hand':
      return page.locator(`[data-region="hand"] button[data-object-id]${labelled}`).nth(place)
    case 'card':
      return page
        .locator(
          `${seat === undefined ? '' : `[data-seat-area="${seat}"] `}button[data-object-id]${labelled}`,
        )
        .and(page.locator(':not([data-region="hand"] *)'))
        .nth(place)
    case 'pick':
      return page.locator(`button[data-candidate]${labelled}`).nth(place)
    case 'player':
      return page.locator(`section[data-seat="${name}"], button[data-tile-seat="${name}"]`).first()
    case 'row':
      return page
        .locator('button,[role="option"],[role="radio"],[role="checkbox"],label')
        .and(page.locator(':not([data-object-id], [data-object-id] *, [data-region="hand"] *)'))
        .filter({ hasText: name, visible: true })
        .last()
    case 'field':
      return page.getByLabel(name).first()
    case 'css':
      return page.locator(rest).first()
    default:
      return roles(kind).nth(place)
  }
}
