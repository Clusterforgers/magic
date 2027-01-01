// Goal: the marks over a picture are whole at every width: words where they fit, else the sign with the same words, what the card is doing first in its column, none beside a stat box that has no room for it and none over the box of a card on its side.
import { describe, expect, it } from 'vitest'
import { permanent } from '@/test-utils/cards'
import { renderTable } from '@/test-utils/tableHarness'
import { Overlay } from './CardOverlay'
import type { Doing } from './doing'
import { markPx } from './markLayout'

const WIDTHS = [44, 55, 62, 76, 90, 110, 140, 200]
const CANT_BLOCK: Doing = {
  key: 'block',
  kind: 'restrict',
  label: "Can't block",
  brief: 'No block',
  words: 'b',
}
const CANT_UNTAP: Doing = {
  key: 'untap',
  kind: 'restrict',
  label: "Doesn't untap",
  brief: 'No untap',
  words: 'u',
}

function draw(width: number, turned: boolean) {
  const object = permanent(
    { tapped: turned, damage: 2, summoning_sick: true },
    { power: 3, toughness: 3, read: true, counters: [['+1/+1', 3]] },
  )
  return renderTable({
    ui: <Overlay object={object} role="attacking" size="compact" turned={turned} width={width} />,
  }).container
}

const words = (mark: Element): string => mark.getAttribute('title') ?? mark.textContent

describe('beside the stat box', () => {
  const overlay = (
    width: number,
    turned: boolean,
    over: Parameters<typeof permanent>[1],
    doing: Doing[] = [],
  ) =>
    renderTable({
      ui: (
        <Overlay
          object={permanent({ tapped: turned, damage: turned ? 1 : 0 }, over)}
          role={null}
          size="normal"
          turned={turned}
          width={width}
          links={{ doing }}
        />
      ),
    }).container

  it('gives up the word for the damage before the words of the counters', () => {
    const box = overlay(82, true, { kind: 'Token', power: 4, toughness: 4, counters: [['+1/+1', 2]] })
    expect(box.querySelector('[data-slot="card-status"]')?.hasAttribute('data-glyph')).toBe(true)
    expect(box.querySelector('[data-slot="card-counter"]')?.textContent).toMatch(/^\+1(\/\+1)? ?×2$/)
  })

  it('writes who checked the rules of a card on its side only where the word clears the box', () => {
    const word = (width: number) =>
      overlay(width, true, { kind: 'Token', power: 1, toughness: 1, read: true }).querySelector(
        '[data-slot="card-read"]',
      )?.textContent
    expect(word(88)).toBe('')
    expect(word(160)).toBe('Read')
  })

  it('stands a counter wider than the room beside a printed box on that box, whole', () => {
    const box = overlay(56, false, { counters: [[{ Other: 'time' }, 3]] })
    const stack = box.querySelector('[data-slot="card-marks-foot"]')
    expect(stack?.className).toContain('max-w-full')
  })

  it('writes no line over the box of a low card on its side', () => {
    const lines = (width: number) =>
      overlay(width, true, { kind: 'Token', power: 1, toughness: 1 }, [
        CANT_BLOCK,
        CANT_UNTAP,
      ]).querySelectorAll('[data-slot="card-doing"]').length
    expect(lines(64)).toBeLessThan(lines(160))
  })
})

describe.each(WIDTHS)('marks over a picture %i px wide', (width) => {
  it.each([false, true])('says all of a mark or draws its sign (turned: %s)', (turned) => {
    const box = draw(width, turned)
    const marks = [...box.querySelectorAll('[data-slot="card-status"], [data-slot="card-counter"]')]
    expect(marks.map(words).join(' ')).toMatch(/2 (dmg|damage) (\+1\/\+1 ×3|3 \+1\/\+1 counters) Attacking/)
    for (const mark of marks)
      if (!mark.hasAttribute('data-glyph')) expect(markPx(mark.textContent, 12)).toBeLessThanOrEqual(width)
  })

  it('puts what the card is doing before who checked its rules', () => {
    const box = draw(width, false)
    const slots = [...box.querySelectorAll('[data-slot="card-marks-head"] > *, [data-slot="card-read"]')].map(
      (mark) => mark.getAttribute('data-slot'),
    )
    expect(slots[0]).toBe('card-status')
    expect(slots.filter((slot) => slot === 'card-read')).toHaveLength(1)
  })
})

describe('a column at the head that is full', () => {
  // The height of a sign and of the mark of who checked the rules, each with the gap after it.
  const ROW = 18
  const READ = 26
  const news = { what: 'New' } as const

  it.each(WIDTHS.flatMap((width) => [false, true].map((turned) => [width, turned] as const)))(
    'cuts no mark of it and sets who checked the rules beside it (%i px, turned: %s)',
    (width, turned) => {
      const object = permanent({ tapped: turned }, { kind: 'Token', read: true, unverified: true })
      const box = renderTable({
        ui: (
          <Overlay
            object={object}
            role="attacking"
            size="compact"
            turned={turned}
            width={width}
            links={{ doing: [], news }}
          />
        ),
      }).container
      const head = box.querySelector<HTMLElement>('[data-slot="card-marks-head"]')
      // On the lowest faces the marks stand in one line over the box, which has its own test.
      if (head?.style.maxHeight === '16px') return
      const tall = [...(head?.children ?? [])].reduce(
        (sum, mark) => sum + (mark.getAttribute('data-slot') === 'card-read' ? READ : ROW),
        -2,
      )
      expect(tall).toBeLessThanOrEqual(Number.parseFloat(head?.style.maxHeight ?? '0'))
      // An upright face this narrow has its word up and no room beside it: the mark is left out whole, never cut.
      const room = turned || width !== 55
      expect(box.querySelectorAll('[data-slot="card-read"]')).toHaveLength(room ? 1 : 0)
    },
  )
})

describe('the one line over the box of a low card on its side', () => {
  // A sign with the gap after it, and what the borders of the face take.
  const SIGN = 18
  const news = { what: 'New' } as const

  it.each([40, 44, 48, 55, 62])('holds whole signs alone at %i px', (width) => {
    const object = permanent({ tapped: true }, { kind: 'Token', power: 2, toughness: 2, read: true })
    const box = renderTable({
      ui: (
        <Overlay
          object={object}
          role="blocked"
          size="compact"
          turned
          width={width}
          links={{ doing: [], news }}
        />
      ),
    }).container
    const line = [...(box.querySelector('[data-slot="card-marks-head"]')?.children ?? [])]
    expect(line.map(words).join(' ')).toMatch(/^Blocked New/)
    if (width <= 48) {
      const signs = line.filter((mark) => mark.hasAttribute('data-glyph'))
      expect(signs).toHaveLength(line.length)
      expect(line.length * SIGN - 2).toBeLessThanOrEqual(width * 0.94)
    }
  })
})
