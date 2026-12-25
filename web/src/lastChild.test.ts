/** Goal: the build asks "a child of this list, not the last" list first, for every way Tailwind writes it, choosing the same elements, and leaves every other selector alone; so no parent off those lists is styled again when a child comes or goes. */
import { describe, expect, it } from 'vitest'
import { listFirst } from '../vite.lastChild'

describe('the selectors of dividers and overlaps', () => {
  it.each([
    [':where(& > :not(:last-child)) {', ':where(:is(& > *):not(:last-child)) {'],
    [':where(.divide-y>:not(:last-child)){', ':where(:is(.divide-y > *):not(:last-child)){'],
    [
      String.raw`:where(.md\:divide-y > :not(:last-child))`,
      String.raw`:where(:is(.md\:divide-y > *):not(:last-child))`,
    ],
  ])('%s asks the list first', (before, after) => expect(listFirst(before)).toBe(after))

  it.each([
    '.last\\:pb-0:last-child {',
    '.a p:not(:last-child) {',
    ':where(.a > :first-child)',
    '.b{gap:1px}',
  ])('leaves %s', (css) => expect(listFirst(css)).toBe(css))

  it('choose the same elements', () => {
    document.body.innerHTML =
      '<ul class="l"><li>1<b>x</b></li><li>2</li><li class="l"><i>3</i><i>4</i></li></ul><p><b>5</b><b>6</b></p>'
    const before = ':where(.l > :not(:last-child))'
    const chosen = [...document.querySelectorAll(before)]
    expect(chosen).toHaveLength(3)
    expect([...document.querySelectorAll(listFirst(before))]).toEqual(chosen)
  })
})
