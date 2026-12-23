/** Plays one flow on one version at one size and measures every step. */
import { exposed, instrument, locate, moved, newWords, survey } from './page.mjs'
import { expertTime } from './klm.mjs'
import { seatGame } from './table.mjs'

export const SIZES = [
  { name: '1400x900', width: 1400, height: 900, touch: false },
  { name: '1280x720', width: 1280, height: 720, touch: false },
  { name: '390x844', width: 390, height: 844, touch: true },
]

/** How long a target may take to come, and how long a press may take to come to rest. */
const COMES_MS = 6000
const RESTS_MS = 1500
const QUIET_MS = 120

/** The commits of a version decide which ways of a flow it has: `since` and `until` name the commit that changed one. */
export const waysOf = (flow, contains) =>
  (flow.ways ?? [{ name: 'path', steps: flow.steps }]).filter(
    (way) =>
      (way.since === undefined || contains(way.since)) && (way.until === undefined || !contains(way.until)),
  )

const rested = (page) =>
  page.evaluate(
    ([quiet, most]) =>
      new Promise((resolve) => {
        const from = performance.now()
        const look = () => {
          const now = performance.now()
          if (now - Math.max(from, window.__bench.quietSince) > quiet || now - from > most) resolve()
          else setTimeout(look, 30)
        }
        look()
      }),
    [QUIET_MS, RESTS_MS],
  )

/** Waits until the target can be pressed where it stands, and holds still there. */
async function reach(page, locator, target) {
  const until = Date.now() + COMES_MS
  let last = null
  for (;;) {
    let now = null
    if ((await locator.count()) > 0 && (await locator.isEnabled().catch(() => false)))
      now = await locator.evaluate(exposed, undefined, { timeout: 500 }).catch(() => null)
    if (now !== null && last !== null && Math.hypot(now.x - last.x, now.y - last.y) < 2) return now
    if (Date.now() > until) {
      // A list that scrolls hides what a player would scroll to; the scroll is the script's and costs a step.
      const scrolled = await locator.scrollIntoViewIfNeeded({ timeout: 500 }).then(
        () => locator.evaluate(exposed),
        () => null,
      )
      if (scrolled !== null) return { ...scrolled, scrolled: true }
      throw new Error(`"${target}" cannot be pressed`)
    }
    last = now
    await page.waitForTimeout(40)
  }
}

/** Opens the flow's start on `servers` and returns the page, ready to be pressed. */
export async function open(browser, servers, flow, size) {
  const context = await browser.newContext({
    viewport: { width: size.width, height: size.height },
    hasTouch: size.touch,
    isMobile: size.touch,
    deviceScaleFactor: 1,
    colorScheme: 'dark',
  })
  await context.addInitScript(instrument)
  const page = await context.newPage()
  const seen = { answers: [], decisions: 0, refused: [], errors: [], across: [] }
  page.on('pageerror', (error) => seen.errors.push(error.message))
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const message = JSON.parse(String(payload))
      if (message.type === 'Answer') seen.answers.push(message.answer)
      else if (message.type !== 'Join' && message.type !== 'Preview') seen.answers.push(message)
    })
    socket.on('framereceived', ({ payload }) => {
      const message = JSON.parse(String(payload))
      if (message.type === 'Decision') seen.decisions += 1
      if (message.type === 'Error') seen.refused.push(message.message)
    })
  })
  if (flow.table !== undefined) {
    const game = await seatGame(servers, flow)
    seen.across = game.across
    await page.goto(game.url)
    await page.locator('[data-decision-id]').first().waitFor({ timeout: 15_000 })
  } else {
    await page.goto(`${flow.dev === true ? servers.dev : servers.web}${flow.path}`)
  }
  if (flow.shows !== undefined) await locate(page, flow.shows).waitFor({ timeout: 15_000 })
  await rested(page)
  return { context, page, seen }
}

async function press(page, step, spot, size) {
  if (size.touch) await page.touchscreen.tap(spot.x, spot.y)
  else await page.mouse.click(spot.x, spot.y)
  if (step.text !== undefined) {
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.type(step.text)
  }
}

/** `field Name = Ada` types after the press; everything else is a press. */
export function stepOf(line) {
  const typed = /^((?:field|css) .*?) = (.*)$/.exec(line)
  return typed === null ? { target: line } : { target: typed[1], text: typed[2] }
}

async function reached(flow, page, seen) {
  const until = Date.now() + 5000
  for (;;) {
    const [seat] = seen.across
    const view = seat === undefined ? null : await seat.look()
    const url = new URL(page.url())
    if (await flow.done({ answers: seen.answers, view, url, page, id: (name) => idOf(view, name) }))
      return true
    if (Date.now() > until) return false
    await page.waitForTimeout(100)
  }
}

const idOf = (view, name) => view?.objects.find((object) => object.name === name)?.id

/** Plays `way` of `flow`. `shots`, when given, takes the start picture and one after each step. */
export async function play(browser, servers, flow, way, size, { shots, inspect } = {}) {
  const { context, page, seen } = await open(browser, servers, flow, size)
  const steps = []
  try {
    const first = await surveyed(page)
    let before = first
    await shots?.(page, 0)
    const audit = await inspect?.(page)
    let asks = true
    for (const [index, line] of way.steps.entries()) {
      const step = stepOf(line)
      const locator = locate(page, step.target)
      const spot = await reach(page, locator, step.target)
      const marks = await page.evaluate(() => ({ ...window.__bench }))
      await press(page, step, spot, size)
      await rested(page)
      const after = await surveyed(page)
      const now = await page.evaluate(() => ({ ...window.__bench }))
      const jump = moved(before.boxes, after.boxes)
      steps.push({
        ...spot,
        ...step,
        asks,
        kind: before.kind,
        first:
          now.changedAt > 0 && now.pressedAt !== null ? Math.max(0, now.changedAt - now.pressedAt) : null,
        opened: now.opened - marks.opened,
        shift: now.shift - marks.shift,
        moved: jump.count,
        words: newWords(before.words, after.words),
      })
      asks = after.decision !== before.decision || now.opened > marks.opened
      before = after
      await shots?.(page, index + 1)
    }
    const ok = await reached(flow, page, seen)
    const failure = ok
      ? null
      : (seen.across.map((seat) => seat.failure).find(Boolean) ??
        seen.refused[0] ??
        'the goal was not reached')
    const time = expertTime(steps, size, size.touch ? 'touch' : 'mouse')
    return {
      ok,
      failure,
      steps,
      start: { decision: first.kind, boxes: first.boxes, words: first.words },
      small: first.small,
      scrolls: first.scrolls,
      errors: seen.errors,
      audit,
      time: time.ms,
      travel: time.travel,
      questions: steps.filter((step) => step.asks).length,
    }
  } catch (error) {
    const kind = await page
      .evaluate(() => document.querySelector('[data-decision-id]')?.getAttribute('data-decision'))
      .catch(() => null)
    await shots?.(page, 'failed').catch(() => undefined)
    return {
      ok: false,
      failure: `step ${steps.length + 1} (${kind ?? 'no question'}): ${error.message}`,
      steps,
      errors: seen.errors,
    }
  } finally {
    for (const seat of seen.across) seat.close()
    await context.close()
  }
}

const surveyed = (page) => page.evaluate(survey)
