/** One player on the way to a deck: presses what a step names as the bench does and keeps what each press cost. */
import { mkdirSync } from 'node:fs'
import path from 'node:path'
import { cardPicture } from '../../vite.pictures.ts'
import { expertTime } from '../lib/klm.mjs'
import { instrument, locate, newWords } from '../lib/page.mjs'
import { press, reach, rested, stepOf, surveyed } from '../lib/play.mjs'

const PASSWORD = 'correct horse battery'

export class Walker {
  constructor(context, page, { at, size, place }) {
    Object.assign(this, { context, page, at, size, place, steps: [], notes: [], shots: 0 })
    mkdirSync(place, { recursive: true })
  }

  static async start(browser, { at, size, theme, place }) {
    const context = await browser.newContext({
      baseURL: at,
      viewport: { width: size.width, height: size.height },
      hasTouch: size.touch,
      isMobile: size.touch,
      colorScheme: theme,
      serviceWorkers: 'block',
    })
    await context.addInitScript(instrument)
    // Drawn here, one a card: pictures that come from another site would hold up what is measured.
    await context.route('**/api/images/**', (route) =>
      route.fulfill({
        contentType: 'image/svg+xml',
        body: cardPicture(new URL(route.request().url()).pathname.replace(/\/\d+\/\w+$/, '')),
      }),
    )
    // The page's own socket, by which a game is given up outside what is counted.
    await context.addInitScript(() => {
      const { send } = WebSocket.prototype
      WebSocket.prototype.send = function (data) {
        window.__say = (text) => send.call(this, text)
        return send.call(this, data)
      }
    })
    const page = await context.newPage()
    page.setDefaultTimeout(15_000)
    // The browser's own question before a reload is counted and answered with Leave.
    const walker = new Walker(context, page, { at, size, place })
    page.on('dialog', (dialog) => {
      walker.notes.push(`the browser asks: ${dialog.type()}`)
      void dialog.accept()
    })
    return walker
  }

  /** Signs a new player up, outside what is counted. */
  async account() {
    this.name = `mira_${Math.random().toString(36).slice(2, 8)}`
    await this.call('POST', '/api/auth/register', { username: this.name, password: PASSWORD })
  }

  /** A request of this player beside the page, to set a way up. */
  async call(method, url, data) {
    const answer = await this.context.request.fetch(url, {
      method,
      headers: { origin: this.at },
      ...(data === undefined ? {} : { data }),
    })
    const text = await answer.text()
    if (!answer.ok()) throw new Error(`${method} ${url}: ${answer.status()} ${text.slice(0, 200)}`)
    return text === '' ? null : JSON.parse(text)
  }

  async open(url) {
    await this.page.goto(url)
    await rested(this.page)
    this.before = await surveyed(this.page)
    this.url = this.page.url()
    await this.picture('start')
  }

  /** Whether `target` can be seen now, for a version that offers it. */
  async has(target, within = 1500) {
    return locate(this.page, target)
      .waitFor({ timeout: within })
      .then(
        () => true,
        () => false,
      )
  }

  /** Does `line` (a step of docs/ui-measure.md, Flows) and counts it. */
  async press(line) {
    const step = stepOf(line)
    const from = Date.now()
    const spot = step.key === undefined ? await reach(this.page, locate(this.page, step.target), line) : {}
    const waited = Date.now() - from
    const opened = await this.page.evaluate(() => window.__bench.opened)
    if (step.key !== undefined) {
      await this.page.keyboard.press(step.key)
      spot.keys = 1
    } else await press(this.page, step, spot, this.size)
    await this.look(line, { ...spot, ...step, waited }, opened)
  }

  /** Types into the field that has the focus. */
  async type(text) {
    const opened = await this.page.evaluate(() => window.__bench.opened)
    await this.page.keyboard.type(text)
    await this.look(`type ${text}`, { keys: text.length, typed: true, waited: 0 }, opened)
  }

  async look(line, step, opened) {
    await rested(this.page)
    const after = await surveyed(this.page)
    const now = await this.page.evaluate(() => window.__bench.opened)
    const windows = Math.max(0, now - opened)
    const last = this.steps.at(-1)
    this.steps.push({
      line,
      ...step,
      // A new page or window is a new question to the player.
      asks: last === undefined || last.windows > 0 || last.moved,
      windows,
      moved: this.page.url() !== this.url,
      words: newWords(this.before?.words ?? {}, after.words),
    })
    this.before = after
    this.url = this.page.url()
  }

  /** Starts the count here: what came before set the way up. */
  begin() {
    this.steps = []
    this.url = this.page.url()
  }

  /** Gives the open game up through the page's own socket, as Concede in the table's menu does; not counted. */
  async concede() {
    await this.page.evaluate(() => window.__say(JSON.stringify({ type: 'Concede' })))
  }

  note(text) {
    this.notes.push(text)
  }

  /** The words of the page, or of the part `css`. */
  async words(css = 'body') {
    return (await this.page.locator(css).first().innerText()).replaceAll(/\s+/g, ' ').slice(0, 1500)
  }

  async picture(name) {
    this.shots += 1
    const file = `${String(this.shots).padStart(2, '0')}-${name}.png`
    await this.page.screenshot({ path: path.join(this.place, file) }).catch(() => undefined)
  }

  async close() {
    await this.context.close()
  }
}

/** What a walk cost: presses, typed characters, the expert time in seconds, windows, words read and scrolls. */
export function costOf({ steps, size }) {
  const sum = (read) => steps.reduce((total, step) => total + read(step), 0)
  return {
    presses: steps.filter((step) => step.typed !== true).length,
    typed: sum((step) => (step.typed === true ? step.keys : (step.text?.length ?? 0))),
    expert: Math.round(expertTime(steps, size, size.touch ? 'touch' : 'mouse').ms / 1000),
    windows: sum((step) => step.windows),
    words: sum((step) => step.words),
    scrolls: steps.filter((step) => step.scrolled === true).length,
  }
}
