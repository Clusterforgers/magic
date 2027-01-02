/** Plays one flow on one version at one size and measures every step. */
import { broughtIn, buttons, exposed, focused, instrument, locate, moved, newWords, survey } from './page.mjs'
import { expertTime } from './klm.mjs'
import { account, answerFrom } from './account.mjs'
import { bridge, Seat, seatGame } from './table.mjs'

const KNOWN = [
  { name: '1400x900', width: 1400, height: 900, touch: false },
  { name: '1280x720', width: 1280, height: 720, touch: false },
  { name: '390x844', width: 390, height: 844, touch: true },
  { name: '844x390', width: 844, height: 390, touch: true },
]
/** The sizes a run plays: `MTG_BENCH_SIZES` names others than the first three. */
export const SIZES =
  process.env.MTG_BENCH_SIZES === undefined
    ? KNOWN.slice(0, 3)
    : KNOWN.filter(({ name }) => process.env.MTG_BENCH_SIZES.split(',').includes(name))

/** How long a target may take to come, and how long a press may take to come to rest. */
const COMES_MS = 6000
/** How long a page busy with itself may take to answer one look. */
const BUSY_MS = 2500
const RESTS_MS = 1500
const QUIET_MS = 120
const HEARD_MS = 3000
/**
 * The least time between two presses, in ms. No player aims at the next control sooner, and the table takes no press on
 * the pass button for 300 ms after a payment (`carryOver.ts`): a play faster than that measures the guard.
 */
const HAND_MS = 320
const STORED = 'cookies,local_storage,indexeddb,cache_storage,service_workers'
/** After how many looks at a target that is there and covered the script scrolls to it. */
const HIDDEN_LOOKS = 12

/** The steps of `way` at `size`: a phone has its own where the interface has another path there. */
const stepsAt = (way, size) => (size.touch ? (way.touch ?? way.steps) : way.steps)

/** The commits of a version decide which ways of a flow it has: `since` and `until` name the commit that changed one. */
export const waysOf = (flow, contains) =>
  (flow.ways ?? [{ name: 'path', steps: flow.steps, touch: flow.touch }]).filter(
    (way) =>
      (way.since === undefined || contains(way.since)) && (way.until === undefined || !contains(way.until)),
  )

/** Waits until the page has changed nothing for a moment, as a player waits before the next press. */
export const rested = (page) =>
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

/** At rest, with the server's word on an answer in: a player does not press before the table has moved on. */
async function settled(page, seen) {
  await rested(page)
  if (!seen.waits) return
  const until = Date.now() + HEARD_MS
  while (seen.waits && Date.now() < until) await page.waitForTimeout(20)
  await rested(page)
}

/** Waits until the target can be pressed where it stands, and holds still there. */
export async function reach(page, locator, target, comes = COMES_MS) {
  const until = Date.now() + comes
  let last = null
  let seen = null
  let hidden = 0
  let tried = false
  let scrolled = false
  for (;;) {
    let now = null
    if ((await locator.count()) > 0 && (await locator.isEnabled({ timeout: BUSY_MS }).catch(() => false))) {
      now = await locator.evaluate(exposed, undefined, { timeout: BUSY_MS }).catch(() => null)
      hidden = now === null ? hidden + 1 : 0
    }
    if (now !== null && last !== null && Math.hypot(now.x - last.x, now.y - last.y) < 2)
      return scrolled ? { ...now, scrolled } : now
    if (hidden > HIDDEN_LOOKS && !tried) {
      // A list that scrolls hides what a player would scroll to; the scroll is part of the step's cost.
      tried = true
      scrolled = await locator.evaluate(broughtIn).catch(() => false)
    }
    if (Date.now() > until) {
      // A target that never comes to rest is pressed where it is, as a player would; `restless` counts the unrest.
      if (seen !== null) return scrolled ? { ...seen, scrolled } : seen
      throw new Error(`"${target}" cannot be pressed`)
    }
    last = now
    seen = now ?? seen
    await page.waitForTimeout(40)
  }
}

/**
 * The browser contexts of one worker, one for each version and size. A context keeps its cache from play to play, so the
 * page's code is not fetched and compiled anew; what the page stored is wiped, so every play starts as a new visitor.
 */
export function rooms(browser) {
  const held = new Map()
  return async (servers, size) => {
    const key = `${servers.web} ${size.name}`
    const known = held.get(key)
    if (known !== undefined) {
      const wiped = [servers.web, servers.dev].map((origin) =>
        known.wipe.send('Storage.clearDataForOrigin', { origin, storageTypes: STORED }),
      )
      await Promise.all(wiped)
      return known.context
    }
    const context = await browser.newContext({
      viewport: { width: size.width, height: size.height },
      hasTouch: size.touch,
      isMobile: size.touch,
      deviceScaleFactor: 1,
      colorScheme: 'dark',
      serviceWorkers: 'block',
    })
    await context.addInitScript(instrument)
    // A flow carries out its payments itself: the table makes one that nothing else needs the mana of (docs/ui-design.md).
    await context.addInitScript(() =>
      localStorage.setItem('mtg.autoChoices', JSON.stringify({ pay_settled: false })),
    )
    // A page that stays open holds the session that wipes.
    held.set(key, { context, wipe: await context.newCDPSession(await context.newPage()) })
    return context
  }
}

/** Bo's token at each table made by `invitation`, by its address. */
const hosts = new Map()

/** The address of an invite: Bo made a game for two on the real server and waits in its lobby. */
async function invitation(servers) {
  const seats = [{ name: 'Bo', deck: 'mono-green' }, { name: 'Seat 2' }]
  const made = await fetch(`${servers.server}/api/games`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ format: 'normal', visibility: 'invite', held: 1, seats }),
  })
  if (!made.ok) throw new Error(`no game to be invited to: ${await made.text()}`)
  const { code, seats: links } = await made.json()
  hosts.set(`/join/${code}`, links[0].token)
  return `/join/${code}`
}

/** The address of an invite whose game went on without you: Bo's friend Cy took the last seat, and both are ready. */
async function begun(servers) {
  const path = await invitation(servers)
  const code = path.split('/').at(-1)
  const taken = await fetch(`${servers.server}/api/join`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ code, name: 'Cy', deck: 'mono-red' }),
  })
  if (!taken.ok) throw new Error(`no seat for Cy: ${await taken.text()}`)
  const { game, token } = await taken.json()
  const host = hosts.get(path)
  const players = [
    new Seat(seatSocket(servers, game, host), 'Bo'),
    new Seat(seatSocket(servers, game, token), 'Cy'),
  ]
  for (const player of players) {
    await player.join(game, servers.protocol)
    player.say({ type: 'Ready' })
  }
  await players[1].look()
  for (const player of players) player.close()
  return path
}

const seatSocket = (servers, game, token) => `${servers.server.replace('http', 'ws')}/ws/${game}/${token}`

/** A game of `names` on the real server with everybody ready: its id, the tokens and the open seats. */
async function dealt(servers, names) {
  const decks = ['mono-red', 'mono-green', 'mono-green']
  const seats = names.map((name, index) => ({ name, deck: decks[index] }))
  const answer = await fetch(`${servers.server}/api/games`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ format: 'normal', visibility: 'invite', held: names.length, seats }),
  })
  if (!answer.ok) throw new Error(`no game to play: ${await answer.text()}`)
  const { game, seats: links } = await answer.json()
  const players = links.map(({ token }, index) => new Seat(seatSocket(servers, game, token), names[index]))
  for (const player of players) {
    await player.join(game, servers.protocol)
    player.say({ type: 'Ready' })
  }
  await players[0].look()
  return { game, players, url: `/game/${game}#seat=0&token=${links[0].token}` }
}

/** The address of your seat in a game with Bo that has just ended: Bo gave it up on the real server. */
async function finished(servers) {
  const { players, url } = await dealt(servers, ['Ada', 'Bo'])
  const over = new Promise((resolve, reject) => {
    const late = setTimeout(() => reject(new Error('the game with Bo never ended')), 10_000)
    players[0].heard = ({ type }) => {
      if (type !== 'GameOver') return
      clearTimeout(late)
      resolve()
    }
  })
  players[1].say({ type: 'Concede' })
  await over
  for (const player of players) player.close()
  return url
}

/** The address of your seat in a game you are out of while Bo and Cy play on. */
async function outOf(servers) {
  const { players, url } = await dealt(servers, ['Ada', 'Bo', 'Cy'])
  players[0].say({ type: 'Concede' })
  await players[1].look()
  for (const player of players) player.close()
  return url
}

/** Opens the flow's start on `servers` in `room` and returns the page, ready to be pressed. */
export async function open(room, servers, flow, size) {
  const context = await room(servers, size)
  let page = await context.newPage()
  const seen = { answers: [], read: [], decisions: 0, refused: [], errors: [], across: [], waits: false }
  const world = flow.account === undefined ? null : account(flow.account)
  if (world !== null) await answerFrom(page, world)
  if (flow.remembers !== undefined)
    // What the browser kept from the last visit; both versions read the same keys.
    await page.addInitScript((kept) => {
      for (const [key, value] of Object.entries(kept))
        if (localStorage.getItem(key) === null) localStorage.setItem(key, JSON.stringify(value))
    }, flow.remembers)
  page.on('pageerror', (error) => seen.errors.push(error.message))
  const heard = (socket) => {
    socket.on('framesent', ({ payload }) => {
      const message = JSON.parse(String(payload))
      if (message.type === 'Answer' || message.type === 'AnswerSame') {
        seen.answers.push(message.answer)
        seen.waits = true
      } else if (message.type !== 'Join' && message.type !== 'Preview') seen.answers.push(message)
    })
    socket.on('framereceived', ({ payload }) => {
      const message = JSON.parse(String(payload))
      seen.waits = false
      if (message.type === 'Decision') seen.decisions += 1
      if (message.type === 'Error') seen.refused.push(message.message)
    })
  }
  page.on('websocket', heard)
  let began = ''
  if (flow.table !== undefined) {
    const game = await seatGame(servers, flow)
    seen.across = game.across
    if (flow.watch === true) {
      // The watcher holds no seat; the bench server has no accounts, so the page watches through your seat (`bridge`).
      await page.routeWebSocket(/\/ws\/[^/]+\/watch$/, (socket) => bridge(game.mine, socket, game.across))
      await page.goto(game.watch)
      await page.locator('[data-region="table"], [data-seat]').first().waitFor({ timeout: 15_000 })
    } else {
      await page.goto(game.url)
      await page.locator('[data-decision-id]').first().waitFor({ state: 'attached', timeout: 15_000 })
    }
  } else {
    const path =
      flow.invited === true
        ? await invitation(servers)
        : flow.begun === true
          ? await begun(servers)
          : flow.finished === true
            ? await finished(servers)
            : flow.out === true
              ? await outOf(servers)
              : flow.path
    began = `${flow.dev === true ? servers.dev : servers.web}${path}`
    await page.goto(began)
  }
  if (flow.before !== undefined) {
    // What the player did before the flow starts; none of it is measured.
    for (const line of flow.before) {
      const step = stepOf(line)
      const locator = locate(page, step.target)
      await locator.waitFor({ timeout: 15_000 })
      await press(page, step, await reach(page, locator, step.target), size)
      await rested(page)
    }
    if (flow.starts !== undefined) await locate(page, flow.starts).waitFor({ timeout: 15_000 })
  }
  if (flow.otherTab !== undefined) {
    // A tab that never saw the first one: only what the browser and the server keep is there. It opens the address the
    // first one stands at, or for 'first' the one it began with.
    const next = await context.newPage()
    if (world !== null) await answerFrom(next, world)
    next.on('websocket', heard)
    await next.goto(flow.otherTab === 'first' ? began : page.url())
    await page.close()
    page = next
  }
  if (flow.shows !== undefined) await locate(page, flow.shows).waitFor({ timeout: 15_000 })
  await rested(page)
  return { page, seen }
}

/** Where a target stands that can be pressed now, else null. */
const boxOf = async (locator) =>
  (await locator.count()) === 0 ? null : ((await locator.evaluate(exposed).catch(() => null))?.box ?? null)

/** How long a press is kept down to count as held, in ms (`HOLD_MS` of the table is 500). */
const HELD_MS = 620
/** How far a player turns the wheel to reach the end of a card's text, in px. */
const WHEEL_PX = 1200

/** What a player does with the pointer besides a press: rest it, hold the press, use the other button or the wheel. */
async function gesture(page, how, { x, y }, size) {
  if (size.touch) {
    const finger = await page.context().newCDPSession(page)
    if (how === 'swipe') {
      await finger.send('Input.synthesizeScrollGesture', { x, y, yDistance: -WHEEL_PX, speed: 4000 })
      return
    }
    if (how !== 'hold') throw new Error(`a finger cannot ${how}`)
    await finger.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
    await page.waitForTimeout(HELD_MS)
    await finger.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    return
  }
  // A pointer that comes to a card moves over it; one put there by a script does not.
  await page.mouse.move(x + 5, y + 5)
  await page.mouse.move(x, y)
  if (how === 'hold') {
    await page.mouse.down()
    await page.waitForTimeout(HELD_MS)
    await page.mouse.up()
  } else if (how === 'right') await page.mouse.click(x, y, { button: 'right' })
  else if (how === 'wheel') await page.mouse.wheel(0, WHEEL_PX)
}

/** The card whose large picture shows its last line now, or null. */
const readToTheEnd = (page) =>
  page.evaluate(() => {
    const panel = document.querySelector('[data-testid="card-preview"]')
    const last = panel?.querySelector('[data-slot="preview-where"]')?.getBoundingClientRect()
    if (last === undefined) return null
    for (
      let box = panel.querySelector('[data-slot="preview-where"]');
      box !== null;
      box = box.parentElement
    ) {
      const { top, bottom } = box.getBoundingClientRect()
      if (last.top < top - 1 || last.bottom > bottom + 1) return null
      if (box === panel) break
    }
    return panel.querySelector('[data-slot="preview-name"]')?.textContent ?? null
  })

/** Takes the option `label` of the native list under `spot`, which the browser opens outside the page; false where there is none. */
const takeOption = (page, spot, label) =>
  page.evaluate(
    ({ x, y, label }) => {
      const list = document.elementFromPoint(x, y)?.closest('select')
      const option = [...(list?.options ?? [])].find((one) => one.label === label)
      if (option === undefined) return false
      list.selectedIndex = option.index
      list.dispatchEvent(new Event('change', { bubbles: true }))
      return true
    },
    { ...spot, label },
  )

/** Presses a step's target at `spot` as the pointer of `size` does, and types, pastes or takes what the step says. */
export async function press(page, step, spot, size) {
  if (step.text !== undefined && (await takeOption(page, spot, step.text))) return
  if (step.how !== undefined) return gesture(page, step.how, spot, size)
  if (size.touch) await page.touchscreen.tap(spot.x, spot.y)
  else await page.mouse.click(spot.x, spot.y)
  if (step.text !== undefined) {
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.type(step.text)
  }
  if (step.paste !== undefined) {
    // The browser's own paste, without the clipboard the plays share.
    await page.evaluate((text) => {
      const field = document.activeElement
      const clipboardData = new DataTransfer()
      clipboardData.setData('text/plain', text)
      const paste = new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true })
      if (field.dispatchEvent(paste)) document.execCommand('insertText', false, text)
    }, step.paste)
  }
}

/** How many keys a walk to a target may take before the target counts as out of reach. */
const FARTHEST = 60
/** Up to how many keys the arrows lead from lit card to lit card: a version whose arrows stop at every card goes on by Tab. */
const LIT_KEYS = 12
/** Where the answers of a question stand: the A key goes there. */
const ANSWERS = '[data-coach="ask"] *, [data-slot="dock-answers"] *, [data-slot="prompt-actions"] *'

const freeKeys = (page) => page.evaluate(() => [null, document.body].includes(document.activeElement))

/**
 * Goes to `locator` as a player who knows the keys does, and presses it: A to the answers, an arrow to the cards where
 * the version has it (`arrows`), Tab from place to place, the arrows inside a group that is one stop (the hand, a row
 * of cards). Answers how many keys it took.
 */
export async function walk(page, locator, target, arrows) {
  for (let keys = 0; keys < FARTHEST; keys += 1) {
    const at = await locator.evaluate(focused, ANSWERS).catch(() => null)
    if (at?.on === true) {
      await page.keyboard.press('Enter')
      return keys + 1
    }
    const leap =
      keys > 0
        ? undefined
        : at?.answer === true
          ? 'a'
          : arrows && at?.card === true
            ? 'ArrowRight'
            : undefined
    await page.keyboard.press(
      leap !== undefined && (leap === 'a' || (await freeKeys(page)))
        ? leap
        : ((keys < LIT_KEYS ? at?.way : undefined) ?? at?.arrow ?? 'Tab'),
    )
  }
  throw new Error(`"${target}" is more than ${FARTHEST} keys away`)
}

/** Presses the main button by its key where the table hears it, else walks to it. */
async function go(page, locator, target, arrows) {
  if (!(await freeKeys(page))) return walk(page, locator, target, arrows)
  await page.keyboard.press('Space')
  return 1
}

/** How often a target is pressed again while the control named after `until` stays off. */
const AGAIN = 2

/** How many boxes move while nobody presses anything: a page at rest stands still. */
async function restless(page) {
  let most = 0
  let before = await surveyed(page)
  for (let look = 0; look < 3; look += 1) {
    await page.waitForTimeout(110)
    const after = await surveyed(page)
    most = Math.max(most, moved(before.boxes, after.boxes).count)
    before = after
  }
  return most
}

const OWED = /^owed /

/**
 * `css textarea << 4 Shock|20 Mountain` pastes the lines after the press; `field Name = Ada` types after the press, and takes the entry Ada of a list; `pick Elf until button Confirm*` presses again while Confirm stays off, for
 * a version whose first press only shows the card. `rest hand Shock` brings the mouse over it, `hold` keeps the press
 * down until it counts as held, `owed` is a press only while the app asks for mana, `right` is the mouse's other button, `wheel` turns the wheel over it and `swipe` is a finger that scrolls it; everything else is one press.
 */
export function stepOf(owed) {
  const line = owed.replace(OWED, '')
  const other = /^(rest|hold|right|wheel|swipe) (.*)$/.exec(line)
  if (other !== null) return { target: other[2], how: other[1] }
  const chord = /^key (.*)$/.exec(line)
  if (chord !== null) return { target: line, key: chord[1] }
  const again = /^(.*?) until (.*)$/.exec(line)
  if (again !== null) return { target: again[1], until: again[2] }
  const pasted = /^((?:field|css) .*?) << (.*)$/.exec(line)
  if (pasted !== null) return { target: pasted[1], paste: pasted[2].replaceAll('|', '\n') }
  const typed = /^((?:field|css) .*?) = (.*)$/.exec(line)
  return typed === null ? { target: line } : { target: typed[1], text: typed[2] }
}

async function reached(flow, page, seen, within = Math.max(4000, flow.comes ?? 0)) {
  const until = Date.now() + within
  for (;;) {
    const [seat] = seen.across
    const view = seat === undefined ? null : await seat.look()
    const url = new URL(page.url())
    if (
      await flow.done({
        answers: seen.answers,
        read: seen.read,
        view,
        url,
        page,
        id: (name) => idOf(view, name),
      })
    )
      return true
    if (Date.now() > until) return false
    await page.waitForTimeout(100)
  }
}

const idOf = (view, name) => view?.objects.find((object) => object.name === name)?.id

/** Plays `way` of `flow`. `shots`, when given, takes the start picture and one after each step. */
export async function play(room, servers, flow, way, size, { shots, inspect } = {}) {
  const { page, seen } = await open(room, servers, flow, size)
  const steps = []
  try {
    // A list still on its way is not the start: the first target is there before anything is measured.
    const [opening] = stepsAt(way, size)
    if (opening !== 'pass' && stepOf(opening).key === undefined) {
      const there = locate(page, stepOf(opening).target).waitFor({ timeout: COMES_MS })
      await there.catch(() => undefined)
      await rested(page)
    }
    const first = await surveyed(page)
    let before = first
    await shots?.(page, 0)
    const audit = await inspect?.(page)
    const moving = await restless(page)
    const also = await Promise.all((flow.also ?? []).map((target) => boxOf(locate(page, target))))
    let asks = true
    const planned = stepsAt(way, size)
    const lines = [...planned]
    const presses = []
    let opened = 0
    let pressed = Number.NEGATIVE_INFINITY
    for (let index = 0; index < lines.length; index += 1) {
      const line = lines[index]
      if (line === 'pass') {
        // Passing goes on for as long as the game still asks; what it takes is the version's own pace.
        if (index > planned.length + 8 || (await reached(flow, page, seen, 700))) break
        lines.push('pass')
      }
      // A payment with one way is made without a press.
      if (OWED.test(line) && before.kind !== 'PayMana') continue
      const step = stepOf(line === 'pass' ? 'css [data-slot="primary-action"]' : line)
      const locator = locate(page, step.target)
      // Before the aim, not after it: a target that still moves is pressed where it stands then.
      const early = pressed + HAND_MS - Date.now()
      if (early > 0) await page.waitForTimeout(early)
      const spot = step.key === undefined ? await reach(page, locator, step.target, flow.comes) : {}
      const marks = await page.evaluate(() => ({ ...window.__bench }))
      pressed = Date.now()
      if (step.key !== undefined) {
        await page.keyboard.press(step.key)
        spot.keys = 1
      } else if (flow.keyboard === true) {
        const keys = await (line === 'pass' ? go : walk)(page, locator, step.target, way.arrows === true)
        for (const one of ['x', 'y', 'size', 'box', 'scrolled']) delete spot[one]
        spot.keys = keys
      } else await press(page, step, spot, size)
      await settled(page, seen)
      const read = await readToTheEnd(page)
      if (read !== null) seen.read.push(read)
      const after = await surveyed(page)
      const now = await page.evaluate(() => ({ ...window.__bench }))
      const jump = moved(before.boxes, after.boxes)
      opened = now.opened
      steps.push({
        ...spot,
        ...step,
        asks,
        kind: before.kind,
        first:
          now.changedAt > 0 && now.pressedAt !== null ? Math.max(0, now.changedAt - now.pressedAt) : null,
        opened: now.opened - marks.opened,
        shift: now.shift - marks.shift,
        slow: now.slow - marks.slow,
        moved: jump.count,
        words: newWords(before.words, after.words),
      })
      asks = after.decision !== before.decision || now.opened > marks.opened
      before = after
      if (step.until !== undefined && (presses[index] ?? 0) < AGAIN) {
        const ready = await locate(page, step.until)
          .isEnabled({ timeout: 300 })
          .catch(() => false)
        if (!ready) {
          presses[index + 1] = (presses[index] ?? 0) + 1
          lines.splice(index + 1, 0, line)
        }
      }
      await shots?.(page, index + 1)
    }
    const ok = await reached(flow, page, seen)
    if (flow.table === undefined && steps.length > 0) {
      // The next page may still be on its way when its address is already there; its windows belong to the press.
      await rested(page)
      steps.at(-1).opened += await page.evaluate(
        (before) => Math.max(0, window.__bench.opened - before),
        opened,
      )
    }
    await shots?.(page, 'end')
    const failure = ok
      ? null
      : (seen.across.map((seat) => seat.failure).find(Boolean) ??
        seen.refused[0] ??
        'the goal was not reached')
    const time = expertTime(steps, size, size.touch ? 'touch' : 'mouse')
    return {
      ok,
      failure,
      there: ok ? undefined : await page.evaluate(buttons),
      answers: ok ? undefined : seen.answers,
      steps,
      start: { decision: first.kind, boxes: first.boxes, words: first.words, also: also.filter(Boolean) },
      small: first.small,
      moving,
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
    const there = await page.evaluate(buttons).catch(() => undefined)
    return {
      there,
      ok: false,
      failure: `step ${steps.length + 1} (${kind ?? 'no question'}): ${error.message}`,
      steps,
      errors: seen.errors,
    }
  } finally {
    for (const seat of seen.across) seat.close()
    await page.close()
  }
}

/** What stands on the page now (`survey`). */
export const surveyed = (page) => page.evaluate(survey)
