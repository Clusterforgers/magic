/** What runs in the page while the faults are looked for: what moves, loses the focus or stays open between two looks. */

/** Installed before the page's own scripts: `window.__faults.take()` gives what was noticed since the last call. */
export function watch() {
  const kept = []
  const named = (element) => {
    if (!(element instanceof Element)) return String(element?.nodeName)
    const slot = element.getAttribute('data-slot') ?? element.getAttribute('data-region')
    const text = (element.getAttribute('aria-label') ?? element.textContent ?? '').replace(/\s+/g, ' ').trim()
    return `${element.tagName.toLowerCase()}${slot === null ? '' : `[${slot}]`} "${text.slice(0, 40)}"`
  }
  try {
    localStorage.setItem('table-tour', 'seen')
  } catch {
    // A page without storage keeps its tour.
  }
  const note = (kind, text) => kept.push({ t: Date.now(), kind, text })
  let sized = performance.now()
  addEventListener('resize', () => (sized = performance.now()), true)

  // The focus was on something that went, and nothing took it.
  let held = null
  let heldName = ''
  addEventListener(
    'focusin',
    (event) => {
      held = event.target
      heldName = named(event.target)
    },
    true,
  )
  // The frame of a table holds still. The strip between the boards moves with their room (`table-settles.spec.ts`).
  const FRAME = ['controls', 'hand', 'bar']
  const places = new Map()
  let bars = ''
  let from = 0
  let looked = 0
  let pressed = -1e9
  let path = ''
  let turned = 0
  // The lobby, the table and the end of a game are pages of one address.
  const pageOf = () =>
    `${location.pathname} ${document.querySelector('[data-region="bar"]') === null} ${document.querySelector('#over-title') === null}`
  let question = ''
  let keyed = false
  const tick = () => {
    requestAnimationFrame(tick)
    const now = performance.now()
    if (now - looked < 60) return
    looked = now
    const root = document.documentElement
    if (root === null || document.body === null) return
    // A new page starts at its top, with the focus nowhere.
    if (pageOf() !== path) turned = now
    path = pageOf()
    const table = document.querySelector('[data-region="bar"]') !== null
    // At a table the keys work wherever the focus is: a press of the mouse on an answer that goes loses nothing.
    if (held !== null && !held.isConnected) {
      // The preview of a card takes the focus from nothing and leaves it there.
      const preview = held.matches('[aria-label="Card preview"]')
      if (document.activeElement === document.body && (keyed || !table) && !preview) {
        const name = heldName
        setTimeout(() => {
          if (document.activeElement === document.body && performance.now() - turned > 700)
            note('focus lost', name)
        }, 400)
      }
      held = null
    }
    const quiet = now - sized > 900
    // The band of a phone's table makes room for the cards of a question.
    const asked = document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') ?? ''
    const makesRoom = asked !== question && Math.min(innerWidth, innerHeight) < 640
    question = asked
    for (const region of FRAME) {
      const box = document.querySelector(`[data-region="${region}"]`)?.getBoundingClientRect()
      const at = box === undefined ? '' : [box.left, box.top, box.width, box.height].map(Math.round).join(',')
      const was = places.get(region)
      // A step of one pixel is a rounding nobody sees.
      const far = (was ?? '').split(',').some((one, index) => Math.abs(one - at.split(',')[index]) > 1)
      if (far && quiet && was !== undefined && was !== '' && at !== '' && was !== at && !makesRoom)
        note('region moved', `${region} ${was} to ${at}`)
      places.set(region, at)
    }
    const has = `${root.scrollHeight > root.clientHeight ? 'down' : ''}${root.scrollWidth > root.clientWidth ? 'across' : ''}`
    if (has !== bars && quiet && now - turned > 3000)
      note('scroll bar', `"${bars}" to "${has}" at ${location.pathname}`)
    bars = has
    // A press that throws the page somewhere else. One that takes the focus to a heading leads there on purpose.
    if (/^H[1-3]$/.test(document.activeElement?.tagName ?? '')) from = scrollY
    const since = now - pressed
    if (Math.abs(scrollY - from) > 120 && quiet && since < 700 && now - turned > 1500) {
      note('page jumped', `${Math.round(from)} to ${Math.round(scrollY)} at ${location.pathname}`)
      from = scrollY
    }
  }
  addEventListener(
    'pointerdown',
    () => {
      pressed = performance.now()
      from = scrollY
      keyed = false
    },
    true,
  )
  addEventListener('keydown', () => (keyed = true), true)
  requestAnimationFrame(tick)
  window.__faults = { take: () => kept.splice(0) }
}

/**
 * What stands wrong on the page now, beyond what the reach gate finds (`e2e/reachAudit.ts`): words that lie over other
 * words, words drawn from nothing and a control that looks alive while it cannot be pressed.
 */
export function wrongs({ exempt }) {
  const found = new Set()
  const styles = new Map()
  const styleOf = (element) => {
    let style = styles.get(element)
    if (style === undefined) styles.set(element, (style = getComputedStyle(element)))
    return style
  }
  const named = (element) => {
    const slot = element.getAttribute('data-slot')
    const text = (element.getAttribute('aria-label') ?? element.textContent ?? '').replace(/\s+/g, ' ').trim()
    return `${element.tagName.toLowerCase()}${slot === null ? '' : `[${slot}]`} "${text.slice(0, 36)}"`
  }
  const skip = exempt.join(',')
  const modals = [...document.querySelectorAll('[role="dialog"][aria-modal="true"], dialog[open]')]
  const modal = modals.at(-1) ?? null
  const range = document.createRange()
  const words = []
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  for (let node = walk.nextNode(); node !== null; node = walk.nextNode()) {
    const text = (node.nodeValue ?? '').replace(/\s+/g, ' ').trim()
    const parent = node.parentElement
    if (text === '' || parent === null || parent.closest('script,style,svg,[inert],[hidden]') !== null)
      continue
    if (
      /\b(undefined|NaN|null|\[object Object\])\b/.test(text) &&
      parent.closest('textarea,code,pre') === null
    )
      found.add(`words of nothing: "${text.slice(0, 60)}" in ${named(parent)}`)
    if (modal !== null && !modal.contains(parent)) continue
    if (skip !== '' && parent.closest(skip) !== null) continue
    const style = styleOf(parent)
    if (
      style.visibility !== 'visible' ||
      !parent.checkVisibility({ contentVisibilityAuto: true, opacityProperty: true })
    )
      continue
    range.selectNodeContents(node)
    // The words of a link in a line that ends in an ellipsis go on behind what stands after it, unseen.
    const cut = style.display === 'inline' ? parent.parentElement : parent
    const edge =
      cut !== null && styleOf(cut).textOverflow === 'ellipsis' ? cut.getBoundingClientRect().right : Infinity
    for (const whole of range.getClientRects()) {
      const right = Math.min(whole.right, edge)
      const line = new DOMRect(whole.left, whole.top, Math.max(0, right - whole.left), whole.height)
      if (line.width < 3 || line.height < 3) continue
      const x = line.left + line.width / 2
      const y = line.top + line.height / 2
      if (x < 0 || y < 0 || x > innerWidth || y > innerHeight) continue
      words.push({ text, parent, line, x, y })
    }
  }
  // Two lines of words drawn over each other, both of them in sight: the one on top does not hide the other.
  for (let i = 0; i < words.length; i += 1)
    for (let j = i + 1; j < words.length; j += 1) {
      const [a, b] = [words[i], words[j]]
      if (a.parent === b.parent) continue
      const across = Math.min(a.line.right, b.line.right) - Math.max(a.line.left, b.line.left)
      const down = Math.min(a.line.bottom, b.line.bottom) - Math.max(a.line.top, b.line.top)
      const least = Math.min(a.line.height, b.line.height)
      if (across < 4 || down < least * 0.45) continue
      // What lies between them: a box with a ground of its own over the lower one is a window, not a clash.
      const x = Math.max(a.line.left, b.line.left) + across / 2
      const y = Math.max(a.line.top, b.line.top) + down / 2
      const stack = document.elementsFromPoint(x, y)
      const [at, bt] = [a, b].map((one) =>
        stack.findIndex((up) => up === one.parent || one.parent.contains(up)),
      )
      if (at === -1 || bt === -1) continue
      const [top, low] = [Math.min(at, bt), Math.max(at, bt)]
      const under = (at < bt ? b : a).parent
      let solid = false
      for (let up = 0; up < low; up += 1) {
        if (stack[up].contains(under)) continue
        const { backgroundColor, backgroundImage } = styleOf(stack[up])
        const alpha = /rgba?\([^)]*[,/]\s*([\d.]+)\)$/.exec(backgroundColor)
        const see = backgroundColor === 'transparent' || backgroundColor === 'rgba(0, 0, 0, 0)'
        if (
          (!see && (alpha === null || !/rgba|\//.test(backgroundColor) || Number(alpha[1]) > 0.6)) ||
          backgroundImage !== 'none'
        )
          solid = true
      }
      if (top >= 0 && !solid)
        found.add(
          `words over words: "${a.text.slice(0, 30)}" and "${b.text.slice(0, 30)}" at ${Math.round(x)},${Math.round(y)}`,
        )
    }
  for (const image of document.querySelectorAll('img'))
    if (image.complete && image.naturalWidth === 0 && image.checkVisibility() && image.getAttribute('src'))
      found.add(`broken picture: ${image.getAttribute('src').slice(0, 80)}`)
  // An id twice, or a name that a reader needs and does not find.
  const ids = new Map()
  for (const one of document.querySelectorAll('[id]')) ids.set(one.id, (ids.get(one.id) ?? 0) + 1)
  for (const [id, count] of ids) if (count > 1 && !id.startsWith('_')) found.add(`id twice: ${id}`)
  for (const one of document.querySelectorAll('button')) {
    if (!one.checkVisibility()) continue
    const says =
      one.getAttribute('aria-label') ??
      one.getAttribute('aria-labelledby') ??
      one.getAttribute('title') ??
      one.textContent
    if (says.trim() === '' && one.querySelector('[aria-label],[alt]') === null)
      found.add(`no name: button ${one.outerHTML.slice(0, 80)}`)
  }
  return [...found]
}
