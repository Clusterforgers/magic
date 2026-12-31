/**
 * Walks around one game with four people: a lobby of long names, two windows at one seat, a chat, a spectator who
 * changes sides, a reload, a concession, the end and the replay. Every page is looked at after every step.
 *
 *   node web/bench/faults/around.mjs --at <web with a database> --out <dir> [--sizes 1400x900,390x844,844x390]
 */
import { chromium } from '@playwright/test'
import { existsSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { Findings } from './games.mjs'
import { listen, look, noticed } from './look.mjs'

const { values: options } = parseArgs({
  options: {
    at: { type: 'string' },
    out: { type: 'string' },
    sizes: { type: 'string', default: '1400x900,390x844,844x390' },
    theme: { type: 'string', default: 'dark' },
  },
})
const findings = new Findings(path.resolve(options.out))
const browser = await chromium.launch({
  executablePath: existsSync('/opt/pw-browsers/chromium')
    ? '/opt/pw-browsers/chromium'
    : process.env.CHROMIUM_PATH,
  ignoreDefaultArgs: ['--hide-scrollbars'],
})

async function around(size) {
  const [width, height] = size.split('x').map(Number)
  const touch = Math.min(width, height) < 400
  let doing = 'opened'
  const people = new Map()
  const open = async (who, context) => {
    const page = await context.newPage()
    page.setDefaultTimeout(8000)
    await listen(page, (kind, text) => findings.add(kind, text, `${size} ${who} after ${doing}`))
    people.set(who, page)
    return page
  }
  const visitor = async (who) => {
    const context = await browser.newContext({
      baseURL: options.at,
      viewport: { width, height },
      hasTouch: touch,
      isMobile: touch,
      colorScheme: options.theme,
    })
    const page = await open(who, context)
    const username = `${who}_${'long_name_'.repeat(2)}${Math.random().toString(36).slice(2, 6)}`
    const made = await context.request.post('/api/auth/register', {
      headers: { origin: options.at },
      data: { username, password: 'correct horse battery' },
    })
    if (!made.ok()) throw new Error(`no account: ${made.status()}`)
    return { context, page, username }
  }
  const see = async () => {
    for (const [who, page] of people) {
      if (page.isClosed()) continue
      // A page behind another one stands still: what opens in it would never be drawn.
      await page.bringToFront()
      const fits = await page.evaluate(() => document.querySelector('[data-region="bar"]') !== null)
      let fresh = false
      const add = (kind, text) => {
        fresh = findings.add(kind, text, `${size} ${who} after ${doing}`) || fresh
      }
      for (const one of await look(page, { fits })) add('look', one)
      for (const { kind, text } of await noticed(page)) add(kind, text)
      if (fresh) await findings.picture(page)
    }
  }
  const step = async (name, act) => {
    doing = name
    await act().catch((error) => findings.add('stuck', error.message.split('\n')[0], `${size} at ${name}`))
    await people.values().next().value.waitForTimeout(500)
    await see()
  }
  const press = (page, name, role = 'button') =>
    page
      .getByRole(role, { name, exact: typeof name === 'string' })
      .first()
      .click()

  const ada = await visitor('ada')
  const bo = await visitor('bo')
  const eve = await visitor('eve')
  let links = []
  let game = ''
  await step('creating a game', async () => {
    await ada.page.goto('/new')
    await ada.page.getByRole('radio', { name: /^Normal/ }).check()
    await ada.page.getByText('Advanced', { exact: true }).click()
    await ada.page.getByRole('checkbox', { name: 'Give every seat its own link' }).check()
  })
  await step('the links of a game', async () => {
    // Two presses in a row: a person in a hurry makes one game.
    await ada.page.getByRole('button', { name: 'Create game' }).dblclick()
    const list = ada.page.getByRole('list', { name: 'Seat links' }).locator('a[data-share-link]')
    await list.first().waitFor()
    links = await list.evaluateAll((all) => all.map((one) => one.getAttribute('href')))
  })
  await step('the lobby', async () => {
    await press(ada.page, /^Open my seat/)
    await bo.page.goto(links[1])
    await bo.page.getByRole('heading', { name: 'Waiting for players' }).waitFor()
    game = new URL(ada.page.url()).pathname.split('/').at(-1)
  })
  await step('a reload in the lobby', () => ada.page.reload())
  await step('ready, twice', async () => {
    await ada.page.getByRole('button', { name: 'Ready', exact: true }).click()
    await press(bo.page, 'Ready')
    await bo.page.getByRole('button', { name: 'Keep', exact: true }).waitFor()
  })
  await step('a stranger watches the opening hands', async () => {
    await eve.page.goto(`/watch/${game}`)
    await eve.page.getByRole('group', { name: 'Watch from' }).waitFor()
  })
  await step('the hands are kept', async () => {
    for (const { page } of [ada, bo]) await press(page, 'Keep')
  })
  for (const key of ['2', '0', '1'])
    await step(`the stranger watches from side ${key}`, () => eve.page.keyboard.press(key))
  await step('a hand is hidden', () => press(bo.page, 'Hide my hand from spectators'))
  await step('a second window at the same seat', async () => {
    const second = await open('ada twice', ada.context)
    await second.goto(ada.page.url())
    await second.locator('[data-region="bar"]').waitFor()
  })
  await step('the first window takes the seat again', () => ada.page.reload())
  await step('a long word in the chat', async () => {
    const { page } = ada
    const sheet = page.getByRole('button', { name: /^Commands, log/ })
    if (await sheet.isVisible()) await sheet.click()
    await press(page, /^Chat/, 'tab')
    const field = page.getByRole('textbox', { name: /message|chat/i }).first()
    await field.fill('Donaudampfschifffahrtsgesellschaftskapitän'.repeat(3))
    await field.press('Enter')
  })
  // The GIFs stand behind the same button where the server has a key for them.
  await step('the emoji of the chat', () => press(ada.page, /^Emoji/))
  await step('the emoji closed again', async () => {
    await ada.page.keyboard.press('Escape')
    await ada.page.waitForTimeout(300)
    await ada.page.keyboard.press('Escape')
  })
  await step('feedback from the table', async () => {
    await press(bo.page, 'Table menu')
    await press(bo.page, 'Feedback')
  })
  await step('the kind of the feedback', () => press(bo.page, 'Hard to use'))
  await step('a long feedback', async () => {
    const text = 'Donaudampfschifffahrtsgesellschaftskapitän '.repeat(20)
    await bo.page.getByRole('textbox', { name: 'What did you want to do?' }).fill(text)
  })
  await step('the feedback sent', () => press(bo.page, 'Send'))
  await step('the table left and entered by going back', async () => {
    await bo.page.goto('/')
    await bo.page.goBack()
    await bo.page.locator('[data-region="bar"]').waitFor()
  })
  await step('conceding', async () => {
    await press(bo.page, 'Table menu')
    await press(bo.page, 'Concede')
    await press(bo.page.getByRole('alertdialog'), 'Concede')
    for (const { page } of [ada, bo, eve]) await page.locator('[data-end]').first().waitFor()
  })
  await step('the replay', async () => {
    await ada.page.goto(`/replay/${game}`)
    await ada.page.getByLabel('Replay', { exact: true }).waitFor()
    await eve.page.goto(`/replay/${game}`)
  })
  await step('the end of the replay', () => ada.page.keyboard.press('End'))
  await step('the replay from the other side', () => eve.page.getByLabel('Seen from').selectOption('1'))
  await step('the lists after the game', async () => {
    await ada.page.goto('/games')
    await bo.page.goto('/stats')
    await eve.page.goto('/')
  })
  await step('the feedback on its page', () => bo.page.goto('/feedback'))
  for (const { context } of [ada, bo, eve]) await context.close()
}

try {
  await Promise.all(
    options.sizes
      .split(',')
      .map((size) => around(size).catch((error) => console.log(`${size}: ${error.message.split('\n')[0]}`))),
  )
  console.log(`${findings.write()} kinds of findings in ${findings.out}/found.tsv`)
} finally {
  await browser.close()
}
process.exitCode = findings.kinds.size === 0 ? 0 : 1
