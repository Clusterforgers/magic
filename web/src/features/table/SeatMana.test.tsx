/** Goal: a seat's mana line says the number first, counts its kinds only where they add up to it, and lists behind a press where the mana comes from, one line for each part, for any seat; a seat that makes none says so only where its place is kept. */
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { ManaNowView, ManaPartView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { fixtureGame } from './dev/devGame'
import { SeatMana } from './SeatMana'

type Kinds = ManaNowView['kinds']

/** The line of `seat` with the given mana. */
function show(now: ManaNowView | undefined, seat = 0, zero = false): HTMLElement {
  const game = fixtureGame({ seats: 2 })
  const { store } = game.session
  const view = must(store.getState().view)
  const players = view.players.map(({ mana_now: _old, ...player }) =>
    player.seat === seat && now !== undefined ? { ...player, mana_now: now } : player,
  )
  store.setState({ view: { ...view, players } })
  return render(
    <GameContext value={game}>
      <SeatMana seat={seat} zero={zero} />
    </GameContext>,
  ).container
}
const made = (total: number, kinds: Kinds, parts: ManaPartView[] = []): ManaNowView => ({
  total,
  kinds,
  parts,
})

describe('the number of a seat', () => {
  // [case, total, W U B R G C, what each kind says]
  it.each<[string, number, Kinds, string[]]>([
    ['one kind has no second number', 4, [0, 0, 0, 0, 4, 0], ['G']],
    ['two kinds that add up are counted', 8, [0, 2, 0, 0, 6, 0], ['U2', 'G6']],
    ['five kinds that add up are counted', 5, [1, 1, 1, 1, 1, 0], ['W1', 'U1', 'B1', 'R1', 'G1']],
    ['a land of either color leaves both uncounted', 1, [1, 1, 0, 0, 0, 0], ['W', 'U']],
    ['sources of several colors among plain ones', 12, [5, 5, 0, 0, 5, 4], ['W', 'U', 'G', 'C']],
  ])('%s', (_name, total, kinds, said) => {
    const line = show(made(total, kinds))
    expect(line.querySelector('[data-slot="mana-total"]')).toHaveTextContent(`${total}mana`)
    const drawn = [...line.querySelectorAll<HTMLElement>('[data-source]')].map(
      (kind) =>
        `${'WUBRGC'['White Blue Black Red Green Colorless'.split(' ').indexOf(kind.dataset['source'] ?? '')]}${/\d+/.exec(kind.textContent)?.[0] ?? ''}`,
    )
    expect(drawn).toEqual(said)
  })

  it.each([0, 1])('lists where the mana of seat %i comes from behind a press', async (seat) => {
    const parts: ManaPartView[] = [
      { from: 'Lands', count: 5, mana: 5 },
      { from: 'Lands', count: 1, mana: 1 },
      { from: 'Creatures', count: 1, mana: 1 },
      { from: 'Named', name: 'Treasure', count: 2, mana: 2 },
      { from: 'Named', name: 'Sol Ring', count: 1, mana: 2 },
      { from: 'Named', name: 'Mind Stone', count: 2, mana: 2 },
      { from: 'Bonus', name: 'Overflowing Mana', mana: 5 },
      { from: 'Pool', mana: 1 },
    ]
    show(made(19, [0, 0, 0, 0, 19, 0], parts), seat)
    await userEvent.click(screen.getByRole('button', { name: /^19 mana now\. 5 lands: 5\./ }))
    const list = must(document.querySelector<HTMLElement>('[data-slot="mana-from"]'))
    const words = within(list)
      .getAllByRole('term')
      .map((term) => term.textContent)
    const amounts = within(list)
      .getAllByRole('definition')
      .map((amount) => amount.textContent)
    expect(words.map((what, at) => `${what}: ${amounts[at]}`)).toEqual([
      '5 lands: 5',
      '1 land: 1',
      '1 creature: 1',
      '2 Treasures: 2',
      'Sol Ring: 2',
      'Mind Stone ×2: 2',
      'Overflowing Mana: +5',
      'In the pool: 1',
    ])
  })

  it.each([
    ['nothing', false, ''],
    ['a zero where its place is kept', true, '0 mana'],
  ])('of a seat that makes none is %s', (_name, zero, said) => {
    expect(show(undefined, 0, zero).textContent).toBe(said)
  })
})
