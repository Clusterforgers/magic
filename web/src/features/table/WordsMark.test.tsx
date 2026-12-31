// Goal: a mark that can be pressed carries the shared press area whatever its caller draws, and one inside a control that speaks for it carries none.
import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { WordsMark } from './WordsMark'

describe('the press area of a small mark', () => {
  it.each([
    ['a chip', 'h-5 px-1'],
    ['no look of its own', undefined],
    ['a mark that already stands somewhere', 'absolute top-0'],
  ])('%s', (_, className) => {
    const { unmount } = render(
      <WordsMark words={['It says this.']} slot="mark" className={className}>
        x
      </WordsMark>,
    )
    const button = screen.getByRole('button', { name: 'It says this.' })
    expect(button).toHaveClass('hit-area')
    expect(button.className).toMatch(/\b(relative|absolute)\b/)
    unmount()
    render(
      <WordsMark plain words={['It says this.']} slot="mark" className={className}>
        x
      </WordsMark>,
    )
    expect(screen.getByRole('img', { name: 'It says this.' })).not.toHaveClass('hit-area')
  })
})
