// Goal: a press by the keyboard keeps the focus near it on a desk, a phone and a phone on its side: after a deck is chosen for a delve it is back on the hero's deck button, after Descend it is within the page and the next Tab goes on from there; "Retry" on a page that could not load leaves the focus at its place on the page while the list loads and once it has, and Tab goes on from there.
import { readFileSync } from 'node:fs'
import path from 'node:path'
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { account, answerFrom } from '../bench/lib/account.mjs'
import { DEV_WEB_URL } from './ports'

const SIZES = [
  [1400, 900],
  [390, 844],
  [844, 390],
] as const

const PAGES = [
  { path: '/precons', asked: /\/api\/precons$/, loaded: 'main [data-slot="play-deck"]' },
  { path: '/decks', asked: /\/api\/decks$/, loaded: 'main [data-deck]' },
  { path: '/games', asked: /\/api\/me\/games/, loaded: 'main [data-game]' },
] as const

for (const { path: at, asked, loaded } of PAGES)
  for (const [width, height] of SIZES)
    test(`Retry on ${at} keeps the keyboard at its place at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await answerFrom(page, account())
      let broken = true
      await page.route(asked, (route) =>
        broken ? route.fulfill({ status: 500, json: { error: 'no' } }) : route.fallback(),
      )
      await page.goto(`${DEV_WEB_URL}${at}`)
      const retry = page.locator('main').getByRole('button', { name: 'Retry' })
      await retry.focus()
      broken = false
      await page.keyboard.press('Enter')
      await expect(page.locator(loaded).first()).toBeVisible()
      await expect
        .poll(() => page.evaluate(() => document.querySelector('main')?.contains(document.activeElement)))
        .toBe(true)
      await page.keyboard.press('Tab')
      expect(await page.evaluate(() => document.activeElement?.closest('main') !== null)).toBe(true)
    })

/** A Delves run as the page reads it. */
const RUN = JSON.parse(readFileSync(path.join(import.meta.dirname, '../bench/lib/delve.json'), 'utf8')).views
  .map

/** The words of what has the focus inside the page, or "the page" when it fell to the body or the header. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const at = document.activeElement
    if (!at?.closest('main')) return 'the page'
    return at.getAttribute('aria-label') ?? at.textContent
  })

for (const [width, height] of SIZES)
  test(`A chosen deck and Descend keep the keyboard at its place at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await answerFrom(page, account())
    const view = structuredClone(RUN)
    Object.assign(view.run, { status: 'Lobby', at: null, cleared: [], votes: {} })
    await page.route(/\/api\/delves\/map(\/act)?$/, async (route) => {
      if (route.request().method() === 'POST') {
        // The run answers after a moment, as a server does: its buttons are off until then.
        await new Promise((done) => setTimeout(done, 300))
        if (route.request().postDataJSON().kind === 'start') {
          view.run.status = { Fight: { game: 'g1' } }
          view.run.at = 0
        }
      }
      await route.fulfill({ json: view })
    })
    await page.goto(`${DEV_WEB_URL}/delves/map`)

    const deck = page.getByRole('button', { name: 'Change deck for Ana' })
    await deck.focus()
    await page.keyboard.press('Enter')
    const window = page.getByRole('dialog')
    await window.locator('[data-deck][aria-pressed="false"]').first().focus()
    await page.keyboard.press('Enter')
    await window.getByRole('button', { name: /^Take / }).focus()
    await page.keyboard.press('Enter')
    await expect(window).toHaveCount(0)
    await expect(deck).toBeEnabled()
    await expect.poll(() => focused(page)).toBe('Change deck for Ana')

    await page.getByRole('button', { name: 'Descend' }).focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('link', { name: /Enter the fight/ })).toBeVisible()
    await expect.poll(() => focused(page)).not.toBe('the page')
    await page.keyboard.press('Tab')
    expect(await focused(page)).not.toBe('the page')
  })
