// Goal: a zone's count names its zone in a word a new player reads, a tile keeps the sign beside it for where the word has no room, and every chip is spoken in full.
import { render, screen } from '@testing-library/react'
import { describe, expect, test } from 'vitest'
import { CountChip } from './PodParts'
import type { ChipDensity } from './PodParts'
import type { ZoneKey } from './podFigures'

const NAMED: readonly [ZoneKey, string][] = [
  ['graveyard', 'Grave'],
  ['exile', 'Exile'],
  ['command', 'Cmdr'],
]

describe.each<ChipDensity>(['panel', 'line', 'tile'])('a chip of the density %s', (density) => {
  test.each(NAMED)('%s is named by its word', (zone, word) => {
    render(<CountChip zone={zone} count={5} density={density} />)
    const chip = screen.getByRole('img', { name: /5 cards$/ })
    expect(chip.querySelector('[data-words]')).toHaveTextContent(word)
    expect(chip.querySelectorAll('[data-sign]')).toHaveLength(density === 'tile' ? 1 : 0)
    expect(chip.hasAttribute('data-terse')).toBe(density === 'tile')
  })

  test.each<ZoneKey>(['hand', 'library'])('%s keeps its sign', (zone) => {
    render(<CountChip zone={zone} count={5} density={density} />)
    const chip = screen.getByRole('img', { name: /5 cards/ })
    expect(chip.querySelector('svg')).not.toBeNull()
    expect(chip.querySelector('[data-words]')).toBeNull()
  })
})

test.each(NAMED)('a row without room shows %s as its sign alone', (zone) => {
  render(<CountChip zone={zone} count={5} density="tile" sign />)
  const chip = screen.getByRole('img', { name: /5 cards$/ })
  expect(chip).toHaveAttribute('data-terse')
  expect(chip).toHaveAttribute('data-short')
  expect(chip.querySelector('[data-sign]')).not.toBeNull()
})
