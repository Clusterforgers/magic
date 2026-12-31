// Goal: the chip of an ability says its effect in the card's own words, without the event or cost before it, a reminder or an ability word, for every shape a printed ability has; a comma inside the event never cuts it, and a text of no known shape stays whole.
import { describe, expect, it } from 'vitest'
import { abilitySays, besides } from './abilitySays'

const TRIGGERS: readonly [string, string][] = [
  ['Whenever another creature enters, you gain 1 life.', 'you gain 1 life'],
  ['When this creature dies, draw a card.', 'draw a card'],
  ['At the beginning of your upkeep, scry 1. (Look at the top card of your library.)', 'scry 1'],
  ['Landfall — Whenever a land you control enters, you may draw a card.', 'you may draw a card'],
  [
    'Whenever you cast a red, white, or blue spell, target creature gets +1/+1.',
    'target creature gets +1/+1',
  ],
  [
    'When this creature transforms into Avacyn, the Purifier, it deals 3 damage to each opponent.',
    'it deals 3 damage to each opponent',
  ],
  ['When this creature enters, if it was kicked, destroy target land.', 'destroy target land'],
  ['When this creature enters, amass Goblins 4.', 'amass Goblins 4'],
  ['When this Aura enters, enchanted creature gains hexproof.', 'enchanted creature gains hexproof'],
  [
    'Whenever you cast an instant spell, Legolas deals 2 damage to any target.',
    'Legolas deals 2 damage to any target',
  ],
  ['Whenever this creature attacks, exile it. Draw a card.', 'exile it. Draw a card'],
]

const ACTIVATED: readonly [string, string][] = [
  ['{T}: Draw a card.', 'draw a card'],
  ['{2}{B}, Sacrifice another creature: Each opponent loses 1 life.', 'each opponent loses 1 life'],
  ['−3: Destroy target creature.', 'destroy target creature'],
  ['Pay 2 life: Add {G}.', 'add {G}'],
  ['{1}{R}: Fire Drake gets +1/+0 until end of turn.', 'Fire Drake gets +1/+0 until end of turn'],
  ['Channel — {1}{B}, Discard this card: Target creature can’t block.', 'target creature can’t block'],
]

describe('what an ability on the stack says', () => {
  it.each(TRIGGERS)('the trigger "%s" says "%s"', (text, says) => {
    expect(abilitySays(text)).toBe(says)
  })

  it.each(ACTIVATED)('the ability "%s" says "%s"', (text, says) => {
    expect(abilitySays(text)).toBe(says)
  })

  it.each([
    'Draw a card.',
    'The Ring tempts you.',
    '',
    'Destroy target creature. Its controller loses 2 life.',
  ])('keeps "%s" whole but for its last full stop', (text) => {
    expect(abilitySays(text)).toBe(text.replace(/\.$/u, ''))
  })

  it.each([
    ['Whenever another creature enters, you gain 1 life.', 'Whenever another creature enters'],
    ['{T}: Draw a card.', '{T}'],
    ['Draw a card.', ''],
    // The effect does not end this text: nothing of it is left out.
    [
      'When this enters, scry 1. (Look at the top card.)',
      'When this enters, scry 1. (Look at the top card.)',
    ],
  ])('of "%s" the rest beside the effect is "%s"', (text, rest) => {
    expect(besides(text, abilitySays(text))).toBe(rest)
  })

  it('never says nothing for a text that says something', () => {
    for (const [text] of [...TRIGGERS, ...ACTIVATED]) expect(abilitySays(text)).not.toBe('')
  })
})
