/** Goal: a choice between two piles shows the cards of each as one press area, at any split and with cards face down, names every card for a screen reader, takes the pile by a press on it, on a card in it, or by its keys exactly once, and starts with focus on the second, which the clock takes. */
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { PileView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'

const cards = fixtureOf(2)
  .view.objects.filter((object) => object.name !== '')
  .slice(0, 5)
const ids = cards.map((object) => object.id)
const source = must(creaturesOf(fixtureOf(2), 0)[0])

function mount(piles: PileView[]) {
  const table = renderDecision(
    { YesNo: { source, text: '' } },
    { asking: { source, question: 'Which pile do you take?', yes: 'One', no: 'Other', piles } },
  )
  const tray = (first: boolean): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`[data-answer=${first ? 'yes' : 'no'}]`))
  return { ...table, tray }
}

const split = (first: number, hidden = 0): PileView[] => [
  { cards: ids.slice(0, first), hidden },
  { cards: ids.slice(first) },
]

describe('two piles', () => {
  it.each([
    ['two and three', split(2), [2, 3]],
    ['all and none', split(5), [5, 0]],
    ['none and all', split(0), [0, 5]],
    ['some face down', split(2, 3), [5, 3]],
  ])('show their cards: %s', (_case, piles, shown) => {
    const { tray } = mount(piles)
    for (const [at, first] of [true, false].entries()) {
      const pile = tray(first)
      expect(pile.querySelectorAll('[data-slot="prompt-picture"]')).toHaveLength(must(shown[at]))
      const names = must(piles[at]).cards.map((id) => must(cards.find((one) => one.id === id)).name)
      for (const name of names) expect(pile.getAttribute('aria-label')).toContain(name)
    }
    expect(tray(false)).toHaveFocus()
  })

  it.each([
    ['y', true],
    ['1', true],
    ['n', false],
    ['2', false],
  ])('are taken once by the key %s', async (key, accepted) => {
    const { user, answer } = mount(split(2))
    await user.keyboard(key)
    expect(answer.mock.calls).toEqual([[{ YesNo: accepted }]])
  })

  it.each([true, false])(
    'are taken once by a press on the pile or a card in it (first: %s)',
    async (first) => {
      const whole = mount(split(2))
      await whole.user.click(whole.tray(first))
      expect(whole.answer.mock.calls).toEqual([[{ YesNo: first }]])
      whole.unmount()
      const card = mount(split(2))
      await card.user.click(must(card.tray(first).querySelector('[data-slot="prompt-picture"]')))
      expect(card.answer.mock.calls).toEqual([[{ YesNo: first }]])
    },
  )

  it('of any other question stay two lines', () => {
    mount([])
    expect(screen.getByRole('button', { name: 'One' })).toBeInTheDocument()
  })
})
