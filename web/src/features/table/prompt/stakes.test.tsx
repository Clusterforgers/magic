/** Goal: a payment says what it leaves of the cards and abilities its player holds: the colour it takes the last of, one it takes too much of, or too little mana at all, for a card, for an ability and for several at once; what it keeps where it keeps all; nothing where nothing is at stake; and the words follow the payment in every home as the player presses another source. */
import { act, render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { AtStake, ManaCost, ManaOption, ManaType } from '@/protocol/generated'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'
import { judged, stakeWords } from './stakes'

const LANDS: readonly (readonly ManaType[])[] = [['Blue'], ['Blue'], ['Green'], ['Red'], ['Green', 'Blue']]
const sources: ManaOption[] = LANDS.flatMap((made, object) =>
  made.map((produces, ability) => ({ source: { object, ability }, produces })),
)
const U: ManaCost = [{ Colored: 'Blue' }]
const NAMES: Record<number, string> = {
  10: 'Counterspell',
  11: 'Lightning Bolt',
  12: 'Hill Giant',
  13: 'Opt',
}
const stake = (object: number, ...costs: ManaCost[]): AtStake => ({ object, costs })

const COUNTER = stake(10, [...U, ...U])
const BOLT = stake(11, [{ Colored: 'Red' }])
const GIANT = stake(12, [{ Generic: 3 }, { Colored: 'Red' }])
const OPT = stake(13, U)

describe('stakeWords', () => {
  it.each<[string, AtStake[], number[], string]>([
    ['nothing at stake', [], [0], ''],
    ['what is kept', [COUNTER], [2, 3], 'Keeps mana for Counterspell.'],
    ['a dual land that still makes the colour', [COUNTER], [0, 2], 'Keeps mana for Counterspell.'],
    ['too little of a colour', [COUNTER], [0, 1], 'Leaves too little {U} for Counterspell.'],
    ['none of a colour', [COUNTER], [0, 1, 4], 'Leaves no {U} for Counterspell.'],
    ['too little mana though the colour is there', [GIANT], [0, 1], 'Leaves too little mana for Hill Giant.'],
    ['what is lost before what is kept', [COUNTER, BOLT], [2, 3], 'Leaves no {R} for Lightning Bolt.'],
    [
      'several lost for two reasons',
      [COUNTER, BOLT],
      [0, 1, 3],
      'Leaves too little {U} for Counterspell. Leaves no {R} for Lightning Bolt.',
    ],
    ['several lost for one reason', [COUNTER, OPT], [0, 1, 4], 'Leaves no {U} for Counterspell and for Opt.'],
    ['more than two in one', [COUNTER, BOLT, OPT], [2], 'Keeps mana for Counterspell and 2 more.'],
    ['an ability', [{ ...BOLT, ability: true }], [3], 'Leaves no {R} to use Lightning Bolt.'],
    [
      'a card with a cheaper way',
      [stake(10, [...U, ...U], [{ Generic: 1 }])],
      [0, 1, 4],
      'Keeps mana for Counterspell.',
    ],
  ])('%s', (_what, stakes, tapped, words) => {
    const spends = tapped.map((object) => {
      const option = sources.find((one) => one.source.object === object)
      if (option === undefined) throw new Error('no such land')
      return { kind: 'tap' as const, option }
    })
    expect(stakeWords(judged(stakes, sources, spends), (id) => NAMES[id] ?? '?')).toBe(words)
  })
})

describe.each([
  ['the panel or the full dock', { width: 1600, height: 1000 }],
  ['the short dock', { width: 1100, height: 800 }],
  ['a phone', { width: 390, height: 844 }],
  ['a phone on its side', { width: 844, height: 390 }],
])('a payment in %s', (_home, viewport) => {
  const said = (): string =>
    ['pay-stake', 'pay-aside']
      .map((slot) => document.querySelector(`[data-slot="${slot}"]`)?.textContent ?? '')
      .join(' ')

  it('says what the payment keeps, and what it leaves no mana for once another land pays', () => {
    render(
      <GameContext value={fixtureGame({ seats: 2, board: 'duel', prompt: 'pay-stakes' })}>
        <TableOptionsContext value={{ viewport }}>
          <GameTable />
        </TableOptionsContext>
      </GameContext>,
    )
    expect(said()).toMatch(/Keeps mana for Doom Blade/)
    // A phone's bar has no tip for the end of a cut line: it takes two.
    const inBar = document.querySelector('[data-home="bar"] [data-slot="pay-aside"]')
    expect(inBar === null || inBar.classList.contains('line-clamp-2')).toBe(true)
    const swamp = document.querySelector<HTMLElement>('button[data-object-id="3"]')
    act(() => swamp?.click())
    expect(said()).toMatch(/Leaves no .* for Doom Blade/)
  })
})
