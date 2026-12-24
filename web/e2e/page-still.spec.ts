// Goal: the game page never scrolls: content that pokes out of the table, a focus or a scroll into view behind a dialog leaves the window, the shell and the table section where they are, at a duel and a boss table from 1400x900 to 1920x1080. Copying the invite link moves nothing in the lobby.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

const TABLES = { duel: 'board=duel', boss: 'seats=4&boss=1&permanents=16' } as const
const SIZES = [
  [1920, 1080],
  [1400, 900],
] as const

for (const [table, query] of Object.entries(TABLES)) {
  for (const [width, height] of SIZES) {
    test(`the ${table} table holds still at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await page.goto(`${DEV_WEB_URL}/dev/table?${query}`)
      await expect(page.locator('header[data-region="bar"]')).toBeVisible()
      const moved = await page.evaluate(() => {
        const section = document.querySelector('section[aria-label="Game table"]')
        const shell = document.querySelector('[data-bleed]')
        const bar = document.querySelector('header[data-region="bar"]')
        if (section === null || shell === null || bar === null) return ['missing']
        // Something far below the table's edge, as a lifted card or a stray popup can be.
        const far = document.createElement('button')
        far.textContent = 'far'
        far.style.cssText = 'position:absolute;top:250vh;left:150vw'
        section.append(far)
        far.scrollIntoView()
        far.focus()
        // A full-window dialog in the bar, as the Spirit moment is, with its button focused.
        const dialog = document.createElement('div')
        dialog.setAttribute('role', 'dialog')
        dialog.className = 'fixed inset-0 z-50 grid place-items-center'
        dialog.innerHTML = '<div style="height:150vh"><button>Haunt the fight</button></div>'
        bar.append(dialog)
        dialog.querySelector('button')?.focus()
        dialog.querySelector('button')?.scrollIntoView({ block: 'end' })
        const out: string[] = []
        if (window.scrollX !== 0 || window.scrollY !== 0)
          out.push(`window ${window.scrollX},${window.scrollY}`)
        for (const element of [document.documentElement, document.body, shell, section]) {
          if (element.scrollTop !== 0 || element.scrollLeft !== 0)
            out.push(`${element.tagName} ${element.scrollLeft},${element.scrollTop}`)
        }
        const box = section.getBoundingClientRect()
        if (box.top !== 0 || box.left !== 0) out.push(`table at ${box.left},${box.top}`)
        return out
      })
      expect(moved).toEqual([])
    })
  }
}

for (const width of [390, 360]) {
  test(`copying the invite link moves nothing in the lobby at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 })
    await page.goto(`${DEV_WEB_URL}/dev/lobby?invites=1`)
    const copy = page.getByRole('button', { name: 'Copy invite link' }).first()
    await expect(copy).toBeVisible()
    const places = () =>
      page.evaluate(() =>
        [...document.querySelectorAll('h1, h2, main button')].map((element) => {
          const { x, y, width, height } = element.getBoundingClientRect()
          return [x, y, width, height].map(Math.round).join(' ')
        }),
      )
    const before = await places()
    await copy.click()
    await expect(copy).toHaveText(/^(Copied|Copy failed)$/)
    expect(await places()).toEqual(before)
  })
}
