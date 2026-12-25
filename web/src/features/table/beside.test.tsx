// Goal: what comes and goes beside the table never changes which element is a last child on the way from the table up to its root, since a browser styles the whole table again when it does: not a card preview, not an effect that flies over it, not the decision sheet, not a menu or dialog added to the page's body.
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { act, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'

const grid = () => must(document.querySelector('[data-slot="table-grid"]'))

/** For the table's grid and each element around it up to the test's container: whether it is the last child. */
function lastChildren(container: HTMLElement): boolean[] {
  const found: boolean[] = []
  for (let at = grid(); at !== container; at = must(at.parentElement))
    found.push(at.nextElementSibling === null)
  return found
}

describe('beside the table', () => {
  it.each([
    ['a desktop', { width: 1600, height: 1000 }],
    ['a laptop', { width: 1024, height: 768 }],
  ])('a preview changes no last child on %s', async (_name, viewport) => {
    const { user, container } = renderTable({ options: { viewport } })
    const before = lastChildren(container)
    const places = [...container.querySelectorAll('[data-beside]')]
    expect(places).toHaveLength(4)
    const drawn = () => places.reduce((sum, one) => sum + one.childElementCount, 0)
    const atRest = drawn()
    await user.hover(must(document.querySelector('[data-area="own"] button[data-object-id]')))
    await waitFor(() => expect(drawn()).toBeGreaterThan(atRest))
    expect(lastChildren(container)).toEqual(before)
    await act(async () =>
      user.unhover(must(document.querySelector('[data-area="own"] button[data-object-id]'))),
    )
    expect(lastChildren(container)).toEqual(before)
  })

  it('holds everything that follows the table, so nothing new becomes its sibling', () => {
    const { container } = renderTable({})
    const section = must(container.querySelector('section[aria-label="Game table"]'))
    expect(section.nextElementSibling).toHaveAttribute('data-beside')
    expect(section.lastElementChild).toHaveAttribute('data-beside')
  })

  it('holds the lines, the sheet and the side panel, which come and go at the end of the table and its main area', () => {
    renderTable({})
    const main = must(document.querySelector('[data-slot="table-main"]'))
    for (const parent of [grid(), main]) expect(parent.lastElementChild).toHaveAttribute('data-beside')
  })

  it('has an element after the root in the page, before what menus and dialogs add', () => {
    const html = readFileSync(path.resolve(import.meta.dirname, '../../../index.html'), 'utf8')
    const body = must(new DOMParser().parseFromString(html, 'text/html').querySelector('body'))
    expect(body.lastElementChild?.hasAttribute('data-beside')).toBe(true)
    expect(must(body.querySelector('#root')).nextElementSibling).not.toBeNull()
  })
})
