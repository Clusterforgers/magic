// Goal: the pod of an attacked seat keeps the whole of a short name, and nothing on its name line lies over anything else, at the widths of a grid of four, with and without teams.
import { expect, test } from './test'
import { DEV_WEB_URL } from './ports'

for (const [width, height, scene] of [
  [1280, 720, 'prompt=attack'],
  [1400, 900, 'prompt=attack'],
  [1920, 1080, 'prompt=attack'],
  [1280, 720, 'prompt=attack-sides&teams=2v2'],
  [1400, 900, 'prompt=attack-sides&teams=2v2'],
] as const)
  test(`an attacked seat keeps its name at ${width}x${height}, ${scene}`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&${scene}&turn=you&step=declareattackers`)
    // The sides at war have declared theirs already.
    if (scene === 'prompt=attack') await page.getByRole('button', { name: 'Choose all attackers' }).click()
    const head = page.locator('[data-slot="pod-head"]:has([data-slot="attack-badge"])').first()
    await expect(head).toBeVisible()
    // The figures a pod carries in a long game, whatever this scene holds.
    await expect
      .poll(() =>
        head.evaluate((line) => {
          const title = line.querySelector('h3')
          if (title === null) return 'no name'
          title.textContent = 'Bo'
          // A long game: the seat has used its clock and saved a timeout, as the pod of two rows shows them.
          const key = line.querySelector('[data-slot="pod-key"]')
          if (key !== null && line.clientHeight > 28 && key.querySelector('[data-slot="turn-time"]') === null)
            for (const [slot, words] of [
              ['bank-mark', '⧗ 2'],
              ['turn-time', '◷ 12:46'],
            ] as const) {
              const mark = document.createElement('span')
              mark.dataset['slot'] = slot
              mark.className = 'shrink-0 text-xs'
              mark.textContent = words
              key.append(mark)
            }
          const parts = [
            ...line.querySelectorAll(
              '[data-slot="name-plate"], [data-slot="board-zoom-toggle"], [data-slot="pod-key"]',
            ),
          ].map((part) => part.getBoundingClientRect())
          const over = parts.some((one, at) => at > 0 && one.left < (parts[at - 1]?.right ?? 0) - 1)
          return `${title.scrollWidth > title.clientWidth ? 'cut' : 'whole'}${over ? ', one over the other' : ''}`
        }),
      )
      .toBe('whole')
  })

for (const [width, height, scene] of [
  [390, 844, 'prompt=attack'],
  [390, 844, 'prompt=attack&boss=1'],
  [844, 390, 'prompt=attack'],
  [1400, 900, 'prompt=attack&boss=1'],
] as const)
  test(`the tile or column of an attacked seat keeps its name at ${width}x${height}, ${scene}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height })
    await page.goto(`${DEV_WEB_URL}/dev/table?seats=4&${scene}&turn=you&step=declareattackers`)
    await page.getByRole('button', { name: 'Choose all attackers' }).click()
    await expect(page.locator('[data-slot="life-forecast"]').first()).toBeAttached()
    const plates = page.locator('[data-attacked] [data-slot="name-plate"]').filter({ visible: true })
    await expect(plates.first()).toBeVisible()
    const cut = await plates.evaluateAll((all) =>
      all.flatMap((plate) => {
        const words = plate.lastElementChild as HTMLElement
        words.textContent = 'Vex'
        // Its own row may cut the plate too.
        const row = plate.parentElement?.getBoundingClientRect().right ?? 0
        const whole = words.scrollWidth <= words.clientWidth && plate.getBoundingClientRect().right <= row + 1
        return whole ? [] : [`${words.scrollWidth} px in ${words.clientWidth}, row ends at ${row}`]
      }),
    )
    expect(cut).toEqual([])
  })
