/**
 * Looks for faults of the interface by using it: whole games of every kind at every size (docs/ui-measure.md, Faults).
 *
 *   node web/bench/faults.mjs --ref <commit> --out <dir> [--only duel-1400] [--minutes 3] [--together 4] [--calm]
 *     [--deeds 'press a command,go back a step']
 */
import { chromium } from '@playwright/test'
import { existsSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { GAMES } from './evening/decks.mjs'
import { Findings, play } from './faults/games.mjs'
import { build, describe, serve } from './lib/build.mjs'

const { values: options } = parseArgs({
  options: {
    ref: { type: 'string' },
    // Servers that run already: web, server, orders and the protocol's version.
    at: { type: 'string' },
    out: { type: 'string' },
    only: { type: 'string' },
    minutes: { type: 'string', default: '3' },
    together: { type: 'string', default: '4' },
    seed: { type: 'string', default: '0' },
    theme: { type: 'string', default: 'dark' },
    calm: { type: 'boolean', default: false },
    // The deeds between two answers, by name: only these, and at half of the answers.
    deeds: { type: 'string' },
  },
})
if (options.out === undefined || (options.ref ?? options.at) === undefined)
  throw new Error('usage: node web/bench/faults.mjs --ref <commit> --out <dir>')
const say = (text) => console.log(`${new Date().toISOString().slice(11, 19)} ${text}`)

let servers
if (options.at === undefined) {
  const version = await describe(options.ref, undefined, { fast: true })
  servers = await serve(await build(version, say))
} else {
  const [web, server, orders, protocol] = options.at.split(',')
  servers = { web, server, orders, protocol: Number(protocol), stop: () => undefined }
}
// With its scroll bars, which a headless browser hides: one that comes and goes moves the page.
const browser = await chromium.launch({
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
  ignoreDefaultArgs: ['--hide-scrollbars'],
})
const findings = new Findings(path.resolve(options.out))
const wanted = options.only?.split(',')
const queue = GAMES.filter(({ id }) =>
  wanted === undefined ? !id.startsWith('game-') : wanted.includes(id),
).map((game) => ({ ...game, seed: game.seed + Number(options.seed) }))
try {
  await Promise.all(
    Array.from({ length: Number(options.together) }, async () => {
      for (let game = queue.shift(); game !== undefined; game = queue.shift()) {
        const until = Date.now() + Number(options.minutes) * 60_000
        const how = { until, calm: options.calm, theme: options.theme, deeds: options.deeds?.split(',') }
        const { id } = game
        await play(browser, servers, game, findings, how)
          .then((end) =>
            say(
              `${id}: ${end.ended ? 'over' : 'stopped'} on turn ${end.turn}, ${end.answers} answers, ${end.stuck} stuck`,
            ),
          )
          .catch((error) => say(`${id}: ${error.message.split('\n')[0]}`))
      }
    }),
  )
  say(`${findings.write()} kinds of findings in ${findings.out}/found.tsv`)
} finally {
  await browser.close()
  servers.stop()
}
process.exitCode = findings.kinds.size === 0 ? 0 : 1
