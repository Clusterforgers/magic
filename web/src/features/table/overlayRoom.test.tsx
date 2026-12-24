// Goal: the marks over a picture are whole at every width: words where they fit, else the sign with the same words, what the card is doing first in its column, and none beside a stat box that has no room for it.
import { describe, expect, it } from 'vitest'
import { permanent } from '@/test-utils/cards'
import { renderTable } from '@/test-utils/tableHarness'
import { Overlay } from './CardOverlay'
import { markWidth } from './faceRoom'

const WIDTHS = [44, 55, 62, 76, 90, 110, 140, 200]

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

describe.each(WIDTHS)('marks over a picture %i px wide', (width) => {
  it.each([false, true])('says all of a mark or draws its sign (turned: %s)', (turned) => {
    const box = draw(width, turned)
    const marks = [...box.querySelectorAll('[data-slot="card-status"], [data-slot="card-counter"]')]
    expect(marks.map(words).join(' ')).toMatch(/2 (dmg|damage) (\+1\/\+1 ×3|3 \+1\/\+1 counters) Attacking/)
    for (const mark of marks)
      if (!mark.hasAttribute('data-glyph')) expect(markWidth(mark.textContent)).toBeLessThanOrEqual(width)
  })

  it('puts what the card is doing before who checked its rules', () => {
    const head = draw(width, false).querySelector('[data-slot="card-marks-head"]')
    const slots = [...(head?.children ?? [])].map((mark) => mark.getAttribute('data-slot'))
    expect(slots[0]).toBe('card-status')
    expect(slots).toContain('card-read')
  })
})
