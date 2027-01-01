// Goal: the viewer's text size is kept and worn by the page at once, a value nobody chose reads as normal, another tab's choice arrives, the menu offers every step, and every size of the type scale in the preview and the side panel follows it while the rest of the page keeps its own.
import { readFileSync } from 'node:fs'
import { act, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { renderTable } from '@/test-utils/tableHarness'
import { setTextSize, textSize, TEXT_SIZE_KEY, TEXT_SIZES } from './textSize'
import { pictureOver } from './previewFit'

const worn = () => document.documentElement.dataset.textSize

afterEach(() => act(() => setTextSize('normal')))

describe('the choice', () => {
  it.each(TEXT_SIZES)('$value is kept and worn', ({ value }) => {
    setTextSize(value)
    expect(textSize()).toBe(value)
    expect(worn()).toBe(value === 'normal' ? undefined : value)
  })

  it.each(['', 'huge', '1.2'])('%j reads as normal', (value) => {
    localStorage.setItem(TEXT_SIZE_KEY, value)
    expect(textSize()).toBe('normal')
  })

  it('takes the choice of another tab', () => {
    localStorage.setItem(TEXT_SIZE_KEY, 'large')
    window.dispatchEvent(new StorageEvent('storage', { key: TEXT_SIZE_KEY }))
    expect(worn()).toBe('large')
  })
})

it('offers every step in the table menu, and the side panel wears it', async () => {
  const user = userEvent.setup()
  renderTable()
  await user.click(screen.getByRole('button', { name: 'Table menu' }))
  const steps = screen.getByRole('group', { name: 'Text size' })
  for (const { value, label } of [...TEXT_SIZES].reverse()) {
    await user.click(within(steps).getByRole('button', { name: label }))
    expect(within(steps).getByRole('button', { name: label })).toHaveAttribute('aria-pressed', 'true')
    expect(textSize()).toBe(value)
  }
  for (const panel of document.querySelectorAll('[data-slot="tabs-content"]'))
    expect(panel).toHaveClass('reads')
})

it('leaves more room for the words under a picture, the larger they are', () => {
  const fit = { dock: 'right', picture: 400, width: 424, maxHeight: 700, top: 0, bottom: null } as const
  const widths = TEXT_SIZES.map(({ factor }) =>
    pictureOver({ ...fit, beside: false }, ['One line of words that runs on. '.repeat(6)], 1400, 0, factor),
  )
  expect(widths).toEqual([...widths].sort((a, b) => b - a))
  expect(new Set(widths).size).toBe(widths.length)
})

describe('the styles', () => {
  const css = readFileSync('src/index.css', 'utf8')
  const block = (from: string) => css.slice(css.indexOf(from), css.indexOf('}', css.indexOf(from)))

  it.each(TEXT_SIZES.slice(1))('grow by the factor of $value', ({ value, factor }) => {
    expect(block(`[data-text-size='${value}'] .reads {`)).toContain(`--reads: ${factor};`)
  })

  it('grow every step up to lg from its usual size, in a scale that stays a variable', () => {
    const usual = block('@theme {')
    const grown = block(':root[data-text-size] .reads {')
    for (const step of ['label', 'xs', 'sm', 'base', 'lg'])
      for (const name of [`--text-${step}`, `--text-${step}--line-height`]) {
        const size = new RegExp(`${name}: ([\\d.]+rem);`).exec(usual)?.[1]
        expect(size, name).toBeDefined()
        expect(grown).toContain(`${name}: calc(${size} * var(--reads));`)
      }
  })
})
