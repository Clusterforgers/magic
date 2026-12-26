/** Goal: the PayMana prompt tells the player in plain words what a cost asks for (hybrid and Phyrexian symbols included), what is still owed, what the last click did and what to do next (choose a source, pay life, confirm, remove a choice or cancel), names the ability a payment is for by its keyword, says what a proposed payment uses and what each of its sources pays, what stays in the pool, and who changed the cost. */
import { describe, expect, it } from 'vitest'
import type { ManaOption } from '@/protocol/generated'
import { cost, source } from '@/test-utils/mana'
import { leftOver } from './payment'
import type { Spend } from './payment'
import { costReasons, costWords, leftOverWords, manaName, paysWords, payText, proposalNote } from './payText'
import type { PayTextInput } from './payText'

const NOTHING = cost('')

describe('costWords', () => {
  it.each([
    ['a free spell', '', 'nothing'],
    ['generic only', '{3}', '3 generic'],
    ['one colour', '{G}', '1 green'],
    ['generic and a colour', '{2}{G}', '2 generic and 1 green'],
    ['three kinds', '{1}{W}{G}', '1 generic, 1 white and 1 green'],
    ['colourless', '{1}{C}{C}', '1 generic and 2 colorless'],
    ['five colours', '{W}{U}{B}{R}{G}', '1 white, 1 blue, 1 black, 1 red and 1 green'],
    ['everything', '{2}{C}{U}{U}', '2 generic, 1 colorless and 2 blue'],
    ['a two-colour hybrid symbol', '{W/U}', '1 white or blue'],
    ['equal hybrid symbols counted together', '{R/W}{R/W}{R/W}', '3 red or white'],
    ['a monocolored hybrid symbol', '{2/W}', '1 white or 2 generic'],
    ['a Phyrexian symbol', '{W/P}', '1 white or 2 life'],
    ['two equal Phyrexian symbols', '{1}{B/P}{B/P}', '1 generic and 2 black or 2 life'],
    ['a hybrid Phyrexian symbol', '{G/U/P}', '1 green or blue or 2 life'],
    ['a colorless hybrid symbol', '{C/W}', '1 colorless or white'],
    ['the colorless Phyrexian symbol', '{C/P}', '1 colorless or 2 life'],
    ['a mixed cost', '{2}{W/P}{G/U/P}', '2 generic, 1 white or 2 life and 1 green or blue or 2 life'],
  ])('%s', (_what, text, words) => {
    expect(costWords(cost(text))).toBe(words)
  })

  it('names the six kinds of mana', () => {
    expect(
      ['White', 'Blue', 'Black', 'Red', 'Green', 'Colorless'].map((m) => manaName(m as 'White')),
    ).toEqual(['white', 'blue', 'black', 'red', 'green', 'colorless'])
  })
})

const GROWTH = cost('{G}')
const EVANGEL = cost('{2}{W}{G}')
const input = (over: Partial<PayTextInput>): PayTextInput => ({
  spell: 'Selesnya Evangel',
  cost: EVANGEL,
  owed: EVANGEL,
  chosen: 0,
  covered: false,
  canAdd: true,
  auto: true,
  cancel: true,
  note: '',
  ...over,
})

describe('payText', () => {
  it.each([
    [
      'before anything is chosen',
      input({}),
      'Pay 2 generic, 1 white and 1 green for Selesnya Evangel. Choose a land or other mana source to use its mana, or pay automatically.',
    ],
    [
      'before anything is chosen, with no automatic payment, which means the cost cannot be paid',
      input({ auto: false }),
      'You cannot pay 2 generic, 1 white and 1 green for Selesnya Evangel with the mana you have. Undo to go back.',
    ],
    [
      'the tax on a block',
      input({ block: true }),
      'Pay 2 generic, 1 white and 1 green for the block. Choose a land or other mana source to use its mana, or pay automatically.',
    ],
    [
      'the tax on a block that cannot be paid',
      input({ block: true, auto: false }),
      'You cannot pay 2 generic, 1 white and 1 green for the block with the mana you have. Add the mana by hand in the Commands panel, or go back to choose other blockers.',
    ],
    [
      'the tax on an attack',
      input({ attack: true }),
      'Pay 2 generic, 1 white and 1 green for the attack. Choose a land or other mana source to use its mana, or pay automatically.',
    ],
    [
      'before anything is chosen, with nothing that can be added',
      input({ canAdd: false }),
      'You cannot pay 2 generic, 1 white and 1 green for Selesnya Evangel with the mana you have. Undo to go back.',
    ],
    [
      'with something chosen',
      input({ chosen: 1, owed: cost('{2}{G}'), note: 'Added white from Plains.' }),
      'Added white from Plains. Still to pay: 2 generic and 1 green. Choose more, or pay the rest for me.',
    ],
    [
      'with something chosen and no automatic payment, which leaves out the offer to pay the rest',
      input({ chosen: 1, owed: GROWTH, auto: false, note: 'Added white from Plains.' }),
      'Added white from Plains. Still to pay: 1 green.',
    ],
    [
      'with something chosen and nothing left to add',
      input({ chosen: 1, owed: GROWTH, canAdd: false }),
      'Still to pay: 1 green. Nothing left can pay it; remove a choice or cancel.',
    ],
    [
      'with something chosen, nothing left to add and no way to cancel',
      input({ chosen: 1, owed: GROWTH, canAdd: false, cancel: false }),
      'Still to pay: 1 green. Nothing left can pay it; remove a choice.',
    ],
    [
      'before anything is chosen, unpayable, with no way to cancel',
      input({ auto: false, cancel: false }),
      'You cannot pay 2 generic, 1 white and 1 green for Selesnya Evangel with the mana you have.',
    ],
    [
      'when the cost is covered',
      input({ chosen: 4, owed: NOTHING, covered: true, note: 'Added green from Forest.' }),
      'Added green from Forest. The cost is covered. Confirm to cast Selesnya Evangel.',
    ],
    [
      'when a free spell needs nothing',
      input({ cost: NOTHING, owed: NOTHING, covered: true, spell: 'Ornithopter' }),
      'Ornithopter costs nothing. Confirm to cast it.',
    ],
    [
      'after a removal that leaves nothing',
      input({ note: 'Cleared the payment.' }),
      'Cleared the payment. Pay 2 generic, 1 white and 1 green for Selesnya Evangel. Choose a land or other mana source to use its mana, or pay automatically.',
    ],
  ])('%s', (_what, given, words) => {
    expect(payText(given)).toBe(words)
  })
})

describe('payText for an ability, by its keyword', () => {
  const plains = {
    spell: 'Angel of the Ruins',
    ability: 'Plainscycling',
    cost: cost('{2}'),
    owed: cost('{2}'),
  }
  it.each([
    [
      'before anything is chosen',
      input(plains),
      'Pay 2 generic for Plainscycling of Angel of the Ruins. Choose a land or other mana source to use its mana, or pay automatically.',
    ],
    [
      'once the cost is covered',
      input({ ...plains, covered: true, chosen: 2, owed: [] }),
      'The cost is covered. Confirm to activate Plainscycling of Angel of the Ruins.',
    ],
    [
      'when it cannot be paid',
      input({ ...plains, canAdd: false, auto: false }),
      'You cannot pay 2 generic for Plainscycling of Angel of the Ruins with the mana you have. Undo to go back.',
    ],
    [
      'an ability no keyword adds',
      input({
        spell: 'Mind Stone',
        ability: 'an ability',
        cost: cost('{1}'),
        owed: [],
        covered: true,
        chosen: 1,
      }),
      'The cost is covered. Confirm to activate an ability of Mind Stone.',
    ],
  ])('%s', (_what, given, words) => {
    expect(payText(given)).toBe(words)
  })
})

describe('the note of a proposed payment', () => {
  it.each([
    [
      'two lands',
      {
        spends: [
          { kind: 'tap', option: source(1, 'G') },
          { kind: 'tap', option: source(2, 'U') },
        ] as Spend[],
        life: [],
      },
      'Pays green from Forest and blue from Island.',
    ],
    [
      'equal lands once with their number',
      {
        spends: [2, 2, 2, 1].map((id): Spend => ({ kind: 'tap', option: source(id, id === 1 ? 'G' : 'U') })),
        life: [],
      },
      'Pays blue from Island ×3 and green from Forest.',
    ],
    [
      'floating mana and life',
      { spends: [{ kind: 'pool', mana: 'Red' }] as Spend[], life: [1] },
      'Pays red from your pool and 2 life.',
    ],
  ])('names %s', (_what, whole, words) => {
    expect(proposalNote(whole, (id) => (id === 1 ? 'Forest' : 'Island'))).toBe(words)
  })

  const NAMES = ['Forest', 'Llanowar Elves', 'Treasure', 'Gold', 'Mutavault']
  const gone = { sacrifice: true }
  it.each([
    ['plain lands alone', [source(0, 'G')], ''],
    ['a creature that taps', [source(0, 'G'), source(1, 'G')], ' It taps Llanowar Elves.'],
    ['a token used up', [{ ...source(2, 'G'), ...gone }], ' It uses up Treasure.'],
    [
      'a land with an ability of its own',
      [source(0, 'G'), { ...source(4, 'G'), other_use: true }],
      ' It taps Mutavault, which can do more than make mana.',
    ],
    ['a creature with an ability', [{ ...source(1, 'G'), other_use: true }], ' It taps Llanowar Elves.'],
    [
      'both',
      [source(1, 'G'), { ...source(2, 'G'), ...gone }, { ...source(3, 'G'), ...gone }],
      ' It uses up Treasure and Gold and taps Llanowar Elves.',
    ],
  ] as const)('says what else %s could do', (_what, options, words) => {
    const whole = { spends: options.map((option): Spend => ({ kind: 'tap', option })), life: [] }
    const note = proposalNote(
      whole,
      (id) => NAMES[id] ?? '',
      (id) => id === 1,
    )
    expect(note.slice(note.indexOf('.') + 1)).toBe(words)
  })
})

describe('payText with a cost that life can pay', () => {
  const GITAXIAN = cost('{1}{U/P}')
  const life = (paid: number, may = true) => ({ paid, after: 20 - paid, may })
  const probe = (over: Partial<PayTextInput>): PayTextInput =>
    input({ spell: 'Gitaxian Probe', cost: GITAXIAN, owed: GITAXIAN, life: life(0), ...over })

  it.each([
    [
      'offers life with the lands before anything is chosen',
      probe({}),
      'Pay 1 generic and 1 blue or 2 life for Gitaxian Probe. Choose a land or other mana source to use its mana, pay 2 life for a Phyrexian symbol, or pay automatically.',
    ],
    [
      'offers life too when the game offers no automatic payment but life can pay',
      probe({ auto: false }),
      'Pay 1 generic and 1 blue or 2 life for Gitaxian Probe. Choose a land or other mana source to use its mana, pay 2 life for a Phyrexian symbol.',
    ],
    [
      'says it cannot be paid when neither mana nor life can',
      probe({ auto: false, canAdd: false, life: life(0, false) }),
      'You cannot pay 1 generic and 1 blue or 2 life for Gitaxian Probe with the mana you have. Undo to go back.',
    ],
    [
      'says what is left after life is chosen',
      probe({
        chosen: 1,
        owed: cost('{1}'),
        life: life(2, false),
        note: 'Paying 2 life instead of blue mana.',
      }),
      'Paying 2 life instead of blue mana. Still to pay: 1 generic. Choose more, or pay the rest for me.',
    ],
    [
      'offers life again while a symbol is still unpaid',
      probe({ chosen: 1, owed: cost('{U/P}'), note: 'Added green from Forest.' }),
      'Added green from Forest. Still to pay: 1 blue or 2 life. Choose more, pay 2 life for a Phyrexian symbol, or pay the rest for me.',
    ],
    [
      'counts the life paid when the cost is covered',
      probe({
        chosen: 2,
        owed: NOTHING,
        covered: true,
        life: { paid: 2, after: 18, may: false },
        note: 'Added green from Forest.',
      }),
      'Added green from Forest. The cost is covered, paying 2 life (18 left). Confirm to cast Gitaxian Probe.',
    ],
    [
      'says nothing about life once it is covered by mana alone',
      probe({ chosen: 2, owed: NOTHING, covered: true, life: life(0) }),
      'The cost is covered. Confirm to cast Gitaxian Probe.',
    ],
  ])('%s', (_what, given, words) => {
    expect(payText(given)).toBe(words)
  })
})

const of = (letter: string, extra: Partial<ManaOption> = {}, id = 1): ManaOption => ({
  ...source(id, letter),
  ...extra,
})

describe('paysWords', () => {
  it.each<[string, ManaOption, string]>([
    ['one mana', of('U'), 'pays U'],
    ['two of its own', of('C', { count: 2 }), 'pays CC'],
    ['one more by another', of('W', { also: ['Green'] }), 'pays WG'],
    ['doubled and one more', of('G', { count: 2, also: ['Green'] }), 'pays GGG'],
    ['given up', of('R', { sacrifice: true }), 'used up, pays R'],
  ])('%s', (_what, option, words) => {
    expect(paysWords(option)).toBe(words)
  })
})

describe('what stays in the pool', () => {
  const tap = (id: number, letter: string, extra: Partial<ManaOption> = {}): Spend => ({
    kind: 'tap',
    option: of(letter, extra, id),
  })
  it.each<[string, string, Spend[], string]>([
    ['nothing over', '{1}{G}', [tap(1, 'G'), tap(2, 'G')], ''],
    ['one of a doubled land', '{G}', [tap(1, 'G', { count: 2 })], '1 {G} stays in your pool.'],
    ['two of a rock', '{1}', [tap(1, 'C', { count: 3 })], '2 {C} stay in your pool.'],
    ['the other colour', '{G}', [tap(1, 'G', { also: ['White'] })], '1 {W} stays in your pool.'],
    ['either of two colours', '{1}', [tap(1, 'G', { also: ['White'] })], '1 mana stays in your pool.'],
    ['a cost not paid yet', '{4}', [tap(1, 'C', { count: 2 })], ''],
  ])('%s', (_what, asked, spends, words) => {
    expect(leftOverWords(leftOver(cost(asked), spends))).toBe(words)
  })
})

describe('why a cost is another than the printed one', () => {
  const card = (...modifiers: [string, string][]) =>
    ({ modifiers: modifiers.map(([effect, from]) => ({ effect, source: from, count: 1 })) }) as never
  it.each<[string, [string, string][], string]>([
    ['nobody changes it', [], ''],
    [
      'a tax',
      [['Costs {1} more', 'Thalia, Guardian of Thraben']],
      'Thalia, Guardian of Thraben: costs {1} more.',
    ],
    [
      'a tax and a reduction',
      [
        ['Costs {1} more', 'Sphere of Resistance'],
        ['Costs {1} less', 'Goblin Electromancer'],
      ],
      'Sphere of Resistance: costs {1} more. Goblin Electromancer: costs {1} less.',
    ],
    ['a change that is no cost', [['+1/+1', 'Glorious Anthem']], ''],
  ])('%s', (_what, modifiers, words) => {
    expect(costReasons(card(...modifiers))).toBe(words)
  })

  it.each([
    ['one line with a count', [2]],
    ['a line for each', [1, 1]],
  ])('counts sources alike: %s', (_what, counts) => {
    const modifiers = counts.map((count) => ({
      effect: 'Costs {1} more',
      source: 'Sphere of Resistance',
      count,
    }))
    expect(costReasons({ modifiers } as never)).toBe('Sphere of Resistance ×2: costs {1} more each.')
  })
})
