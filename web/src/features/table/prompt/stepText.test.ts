// Goal: every kind of step an announcement takes reads in few words on its chip and in full in its tip, a choice of nothing says so and more than two names are counted.
import { describe, expect, it } from 'vitest'
import type { StepChoice, Target } from '@/protocol/generated'
import { saidAgain, stepWords } from './stepText'

const names = {
  seat: (seat: number): string => ['Ana', 'Bo'][seat] ?? '?',
  object: (id: number): string => `Card ${id}`,
}
const object = (id: number): Target => ({ Object: { id, counter: 0 } })

describe('stepWords', () => {
  const cases: [string, StepChoice, string, string][] = [
    ['a way', { Option: { Label: 'Overload {6}{U}' } }, 'Overload {6}{U}', 'Overload {6}{U}'],
    ['one cost', { Costs: ['Kicker {5}'] }, 'Kicker {5}', 'Kicker {5}'],
    ['a gift', { Costs: ['Gift a card to player 2'] }, 'Gift a card to Bo', 'Gift a card to Bo'],
    ['no cost', { Costs: [] }, 'No extra cost', 'No extra cost'],
    ['two costs', { Costs: ['Kicker {1}', 'Buyback {3}'] }, 'two extra costs', 'Kicker {1}, Buyback {3}'],
    [
      'a cost paid twice',
      { Times: { cost: 'Multikicker {2}', times: 2 } },
      'Multikicker {2} ×2',
      'Multikicker {2} ×2',
    ],
    ['one mode', { Modes: ['Draw a card.'] }, 'Draw a card', 'Draw a card'],
    ['a mode without words', { Modes: [''] }, 'A mode', 'A mode'],
    ['no mode', { Modes: [] }, 'No mode', 'No mode'],
    ['two modes', { Modes: ['Draw a card.', 'Gain 2 life.'] }, '2 modes', 'Draw a card; Gain 2 life'],
    ['X', { X: 3 }, 'X = 3', 'X = 3'],
    ['another number', { Number: 7 }, '7', '7'],
    ['a player', { Targets: [{ Player: 1 }] }, '→ Bo', '→ Bo'],
    ['two targets', { Targets: [{ Player: 0 }, object(7)] }, '→ Ana, Card 7', '→ Ana, Card 7'],
    [
      'three targets',
      { Targets: [object(1), object(2), object(3)] },
      '→ 3 targets',
      '→ Card 1, Card 2, Card 3',
    ],
    ['no target', { Targets: [] }, 'No target', 'No target'],
    [
      'a sacrifice',
      { Cards: { cards: [4], text: 'Sacrifice a creature.' } },
      'Card 4',
      'Sacrifice a creature. Card 4',
    ],
    [
      'counters of two permanents',
      {
        Counters: {
          counters: [
            { on: 1, counter: '+1/+1', count: 2 },
            { on: 2, counter: { Other: 'stun' }, count: 1 },
          ],
          text: 'Remove 3 counters.',
        },
      },
      '2 +1/+1 from Card 1, 1 stun from Card 2',
      'Remove 3 counters. 2 +1/+1 from Card 1, 1 stun from Card 2',
    ],
    ['an empty pile', { Pile: { name: 'first', cards: [] } }, 'First: nothing', 'First: nothing'],
    [
      'a pile',
      { Pile: { name: 'second', cards: [4, 5] } },
      'Second: Card 4, Card 5',
      'Second: Card 4, Card 5',
    ],
    [
      'a big pile',
      { Pile: { name: 'first', cards: [1, 2, 3] } },
      'First: 3 cards',
      'First: Card 1, Card 2, Card 3',
    ],
    ['no card', { Cards: { cards: [], text: '' } }, 'No card', 'No card'],
    [
      'shares',
      {
        Shares: [
          [object(1), 3],
          [{ Player: 1 }, 1],
        ],
      },
      '3 to Card 1, 1 to Bo',
      '3 to Card 1, 1 to Bo',
    ],
  ]
  it.each(cases)('%s', (_name, chose, short, full) => {
    expect(stepWords(chose, 0, names)).toEqual({ short, full })
  })
})

describe('a question that says a mode again', () => {
  it.each([
    ['Destroy target creature', 'Destroy target creature.', true],
    ['Destroy target creature', 'Destroy Evil: Destroy target creature.', true],
    ['Boros Charm deals 4 damage to any target', 'Deal 4 damage to any target.', true],
    ['Boros Charm deals 4 damage to any target', 'Boros Charm: Deal 4 damage to any target.', true],
    ['Destroy target creature', 'Destroy target enchantment.', false],
    ['Target creature gains flying', 'Target creature gains reach.', false],
    ['You gain 2 life', 'Choose a color.', false],
    ['Draw a card', 'Discard a card.', false],
    ['', 'Destroy target creature.', false],
    ['Destroy target creature', '', false],
  ])('%s under %s: %s', (words, asked, again) => {
    expect(saidAgain(words, asked)).toBe(again)
  })
})
