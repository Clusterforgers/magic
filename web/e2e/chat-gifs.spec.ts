// Goal: in a real browser a known GIF goes with two presses and no request for results, the star of a GIF is a press of its own that sends nothing, and the reader's GIFs stand whole inside the chat, for players and spectators at every size, light and dark. The emoji show whole rows on a phone, whichever way up it is held. A stub answers for KLIPY; nothing leaves this machine.
import type { Page } from '@playwright/test'
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const kept = (id: string) => ({
  gif: {
    id,
    title: `The ${id}`,
    url: `https://static.klipy.com/e2e/${id}.webp`,
    width: 300,
    height: 200,
  },
  small: `https://static.klipy.com/e2e/${id}-xs.webp`,
})
const OWN = {
  used: ['cat', 'dog'].map(kept),
  favourites: ['dog', 'owl', 'fox', 'bee', 'ant'].map(kept),
}
const PICTURE =
  '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="teal"/></svg>'

/** The chat of the development table, with what was asked of the service. */
async function openChat(page: Page, talk: string): Promise<string[]> {
  const asked: string[] = []
  await page.route('https://static.klipy.com/**', (route) =>
    route.fulfill({ contentType: 'image/svg+xml', body: PICTURE }),
  )
  await page.route('https://api.klipy.com/**', (route) => {
    asked.push(new URL(route.request().url()).pathname.split('/').slice(5).join('/'))
    return route.fulfill({ status: 429, headers: { 'access-control-allow-origin': '*' }, body: '' })
  })
  await page.addInitScript((own) => localStorage.setItem('mtg.gifs.guest', own), JSON.stringify(OWN))
  await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&talk=${talk}`)
  // A dev server's first page compiles as it loads.
  await expect(page.locator('header[data-region="bar"]')).toBeVisible({ timeout: 25_000 })
  const sheet = page.getByRole('button', { name: /^Commands, log, chat and stack/ })
  const tab = page.getByRole('tab', { name: /^Chat/ })
  await expect(sheet.or(tab).first()).toBeVisible()
  if (!(await tab.isVisible())) await sheet.click()
  await tab.click()
  return asked
}

const SIZES = [
  [1400, 900, false],
  [390, 844, true],
  [844, 390, true],
] as const

for (const [width, height, touch] of SIZES)
  for (const [who, talk, scheme] of [
    ['player', 'gif', 'dark'],
    ['spectator', 'gif.watch', 'light'],
  ] as const) {
    test.describe(`${who} at ${width}x${height}, ${scheme}`, () => {
      test.use({ viewport: { width, height }, hasTouch: touch, isMobile: touch, colorScheme: scheme })

      test('a known GIF goes with two presses, and a star sends nothing', async ({ page }) => {
        const asked = await openChat(page, talk)
        const press = async (name: string) => {
          const button = page.getByRole('button', { name, exact: true }).last()
          await (touch ? button.tap() : button.click())
        }
        const lines = page.locator('img[data-slot="chat-gif"]')
        await expect(lines).toHaveCount(1)

        await press('Emoji and GIFs')
        await press('Send The cat')
        await expect(lines).toHaveCount(2)
        expect(asked).toEqual(['share/cat'])

        // A line somebody sent: the star lies in sight at the end of the list, where the reader is.
        await press('Add The cat to your favourites')
        await press('Emoji and GIFs')
        await press('GIF')
        const picker = page.getByRole('group', { name: 'GIFs' })
        const star = picker.getByRole('button', { name: 'Remove The cat from your favourites' })
        const box = await star.boundingBox()
        expect(box?.width).toBeGreaterThanOrEqual(touch ? 44 : 28)
        expect(box?.height).toBeGreaterThanOrEqual(touch ? 44 : 28)
        await press('Remove The cat from your favourites')
        await expect(picker).toBeVisible()
        await expect(lines).toHaveCount(2)
        expect(asked, 'the picker asks for no results').toEqual(['share/cat'])

        // Nothing sticks out sideways, and the first row can be seen whole.
        const fits = await picker.evaluate((element) => {
          const outer = element.getBoundingClientRect()
          const tiles = [...element.querySelectorAll('li')].map((each) => each.getBoundingClientRect())
          const first = tiles[0]
          return (
            first !== undefined &&
            tiles.every(({ left, right }) => left >= outer.left - 1 && right <= outer.right + 1) &&
            first.top >= outer.top &&
            first.bottom <= outer.bottom + 8 &&
            outer.right <= window.innerWidth
          )
        })
        expect(fits).toBe(true)

        await page.getByRole('searchbox', { name: 'Search KLIPY' }).fill('owl')
        await expect(page.getByText(/^KLIPY takes no more searches for now/)).toBeAttached()
        await press('Send The owl')
        await expect(lines).toHaveCount(3)
      })
    })
  }

for (const [width, height, talk, least] of [
  [390, 844, 'gif', 3],
  [360, 740, 'gif', 3],
  [390, 844, 'on', 4],
  [360, 740, 'on', 4],
  [844, 390, 'gif', 2],
  [844, 390, 'on', 2],
] as const)
  test.describe(`a phone at ${width}x${height}, talk=${talk}`, () => {
    test.use({ viewport: { width, height }, hasTouch: true, isMobile: true })

    test(`shows ${least} whole rows of emoji at once over the box`, async ({ page }) => {
      await openChat(page, talk)
      await page.getByRole('button', { name: /^Emoji/ }).tap()
      const picker = page.locator('[data-slot="emoji-picker"]')
      await expect(picker.getByRole('button').first()).toBeVisible()
      await picker
        .getByRole('region', { name: 'Faces' })
        .getByRole('button')
        .first()
        .evaluate((face) => {
          face.scrollIntoView({ block: 'start' })
        })
      const rows = () =>
        picker.evaluate((element) => {
          const box = element
            .closest('[data-slot="composer"]')
            ?.querySelector('form')
            ?.getBoundingClientRect()
          const seen = [...element.querySelectorAll('button')].flatMap((button) => {
            const { x, y, width: w, top, bottom } = button.getBoundingClientRect()
            const hit = (at: number) => button.contains(document.elementFromPoint(x + w / 2, at))
            return bottom <= (box?.top ?? 0) && hit(top + 3) && hit(bottom - 3) ? [Math.round(y)] : []
          })
          return new Set(seen).size
        })
      await expect.poll(rows).toBeGreaterThanOrEqual(least)
    })
  })
