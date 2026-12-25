// Goal: "a choice window stands over the boards" and "the sheet is open" reach the styles as marks on the page's root: a mark stands while anyone holds it, goes with the last holder, and no stylesheet of the client asks the same with a `:has()` on an element that holds the whole table, which would style every element of the table again at each change of the page.
import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { CHOICE_OVER, SHEET_OVER, useRootMark } from './useRootMark'

const root = document.documentElement

function Holder({ mark, on }: { mark: `data-${string}`; on: boolean }) {
  useRootMark(mark, on)
  return null
}

describe('a mark on the root', () => {
  it.each([CHOICE_OVER, SHEET_OVER] as const)('%s stands while one holder is on', (mark) => {
    const two = (first: boolean, second: boolean) => (
      <>
        <Holder mark={mark} on={first} />
        <Holder mark={mark} on={second} />
      </>
    )
    const { rerender, unmount } = render(two(false, false))
    for (const [first, second] of [
      [true, false],
      [true, true],
      [false, true],
      [false, false],
      [true, true],
    ] as const) {
      rerender(two(first, second))
      expect(root.hasAttribute(mark), `${first} ${second}`).toBe(first || second)
    }
    unmount()
    expect(root.hasAttribute(mark)).toBe(false)
  })
})

describe('the stylesheets', () => {
  const source = path.resolve(import.meta.dirname, '../..')
  const sheets = readdirSync(source, { recursive: true, encoding: 'utf8' }).filter((file) =>
    file.endsWith('.css'),
  )
  const WHOLE =
    /(?::root|\bhtml|\bbody|\[data-slot='table-(?:grid|main)'\]|\[data-(?:phase|board-choice)(?:=[^\]]*)?\])(?::not\()?:has\(/

  it('are found', () => expect(sheets.length).toBeGreaterThan(5))

  it.each(sheets)('%s asks nothing of the whole table with :has()', (file) => {
    const css = readFileSync(path.join(source, file), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    expect(css.split('\n').filter((line) => WHOLE.test(line))).toEqual([])
  })
})
