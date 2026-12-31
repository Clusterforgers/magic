/** A recorded game (`frames.jsonl`) played into the page of any version: what `again.mjs` and `said.mjs` share. */
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { HEIGHTS, tableOf } from './decks.mjs'
import { previewOf, script } from './frames.mjs'

/** The objects of a file with one JSON object a line. */
export const linesOf = (file) =>
  readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line))

/** How the browser of the bench starts. */
export const BROWSER = {
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
}

/** Opens `game` of the evening in `run` on the pages of `servers`: `sendUntil(t)` plays its frames up to the moment `t`. */
export async function replayed(browser, servers, run, game, { light = false } = {}) {
  const { heard, forecasts } = script(linesOf(path.join(path.resolve(run), game.id, 'frames.jsonl')))
  const touch = HEIGHTS[game.size] === 390 || game.size === 390
  const context = await browser.newContext({
    viewport: { width: game.size, height: HEIGHTS[game.size] },
    hasTouch: touch,
    isMobile: touch,
    deviceScaleFactor: touch ? 2 : 1,
    colorScheme: light ? 'light' : 'dark',
    serviceWorkers: 'block',
  })
  const page = await context.newPage()
  let socket = null
  let next = 0
  const joined = new Promise((resolve) => {
    void page.routeWebSocket(/\/ws\//, (route) => {
      route.onMessage((text) => {
        const message = JSON.parse(String(text))
        if (message.type === 'Join' && socket === null) {
          socket = route
          resolve()
        }
        if (message.type !== 'Preview') return
        const known = forecasts.get(previewOf(message))
        if (known !== undefined) route.send(known)
      })
    })
  })
  const { game: id, player } = JSON.parse(heard[0].text)
  // The server behind the page never heard of the game, so the names of its seats come from here.
  const { format, seats } = tableOf(game)
  await page.route(`**/api/games/${id}`, (route) =>
    route.fulfill({
      json: {
        format,
        started: true,
        seats: seats.map(({ name }, seat) => ({ seat, name })),
        connected: seats.map((_, seat) => seat),
        ready: seats.map((_, seat) => seat),
        result: null,
        visibility: 'invite',
        manual_play: false,
      },
    }),
  )
  await page.goto(`${servers.web}/game/${id}#seat=${player}&token=again`)
  await joined
  const sendUntil = (t) => {
    for (; next < heard.length && heard[next].t <= t; next += 1) socket.send(heard[next].text)
  }
  /** Plays the frames up to `at`, the last `live` ms of them at the pace they were recorded at. */
  const playTo = async (at, live) => {
    sendUntil(at - live)
    const began = Date.now()
    while (Date.now() - began < live) {
      sendUntil(at - live + Date.now() - began)
      await page.waitForTimeout(30)
    }
    sendUntil(at)
  }
  return { page, context, heard, playTo }
}
