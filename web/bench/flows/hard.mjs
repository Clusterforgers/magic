/**
 * The plays that are hardest to carry out among the cards played most (docs/ui-abilities.md, The kinds and their cost):
 * cards put back in an order, several modes with a target each, shares, piles, a large library, costs paid with cards.
 * Shaped as the flows of `table.mjs`.
 */
import { duel, gone, last, on } from './told.mjs'

const PAY = 'owed button Confirm payment'
/** The order of cards put back is a question of its own. */
const ORDER = 'button Confirm order*'
/** Cards put back lie in the order of the presses. */
const ORDERED_BY_PRESS = '2949a4b5a'
/** The rest of looked-at cards goes to the bottom as it lies, unless the player orders it. */
const REST_AS_IT_LIES = '2949a4b5a'
const CAST = /land|cast|play|main|use/i
const rich = {
  hand: ['Forest*3'],
  battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears', 'Sol Ring', 'Smothering Tithe'],
}
const library = [
  ...['Llanowar Elves', 'Serra Angel', 'Hill Giant', 'Craw Wurm', 'Grizzly Bears', 'Centaur Courser'],
  ...['Kitchen Finks', 'Wood Elves', 'Acidic Slime', 'Bloodbraid Elf', 'Mulldrifter', 'Inferno Titan'],
  ...['Solemn Simulacrum', 'Giant Growth', 'Lightning Bolt', 'Counterspell', 'Doom Blade', 'Murder'],
  ...['Sol Ring', 'Arcane Signet', 'Cultivate', 'Opt', 'Forest*12', 'Island*8', 'Swamp*6', 'Mountain*6'],
]
const top = ['Serra Angel', 'Opt', 'Craw Wurm', 'Hill Giant', 'Murder', 'Island*10']
const held = (view, name) => view.objects.some((one) => one.name === name && one.zone?.Hand === 0)
const inYard = (view, name) => view.objects.some((one) => one.name === name && one.zone?.Graveyard === 0)

export const HARD = [
  {
    id: 'put-back-in-order',
    goal: 'Cast Brainstorm and put Forest and then Hill Giant from your hand on top of your library.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseCards', 'OrderCards'],
    table: duel({ hand: ['Brainstorm', 'Hill Giant', 'Forest'], battlefield: ['Island'], library: top }),
    ways: [
      {
        name: 'the cards, then their order',
        until: ORDERED_BY_PRESS,
        steps: ['hand Brainstorm', PAY, 'hand Forest', 'hand Hill Giant', 'button Confirm*', ORDER],
      },
      {
        name: 'the cards in their order',
        since: ORDERED_BY_PRESS,
        steps: ['hand Brainstorm', PAY, 'hand Forest', 'hand Hill Giant', 'button Confirm*'],
      },
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view, answers }) =>
      inYard(view, 'Brainstorm') && !held(view, 'Hill Giant') && last(answers, 'OrderCards')?.length === 2,
  },
  {
    id: 'two-of-five',
    goal: 'Cast Stock Up and put Serra Angel and Opt into your hand.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseCards', 'OrderCards'],
    table: duel({ hand: ['Stock Up'], battlefield: ['Island*3'], library: top }),
    ways: [
      {
        name: 'the order of the rest asked each time',
        until: REST_AS_IT_LIES,
        steps: ['hand Stock Up', PAY, 'pick Serra Angel', 'pick Opt', 'button Confirm*', ORDER],
      },
      {
        name: 'the rest as it lies',
        since: REST_AS_IT_LIES,
        steps: ['hand Stock Up', PAY, 'pick Serra Angel', 'pick Opt', 'button Confirm*'],
      },
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view, answers }) => inYard(view, 'Stock Up') && last(answers, 'OrderCards')?.length === 3,
  },
  {
    id: 'modes-with-targets',
    goal: "Cast Casualties of War and destroy Bo's Sol Ring, Centaur Courser and Smothering Tithe.",
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Casualties of War'], battlefield: ['Swamp*3', 'Forest*3'] }, rich),
    steps: [
      'hand Casualties of War',
      'button Destroy target artifact*',
      'button Destroy target creature*',
      'button Destroy target enchantment*',
      'button Confirm modes*',
      'card Sol Ring @1',
      'card Centaur Courser @1',
      'card Smothering Tithe @1',
      PAY,
      'pass',
    ],
    fewest: { clicks: 9, questions: 3 },
    done: ({ view }) =>
      ['Sol Ring', 'Centaur Courser', 'Smothering Tithe'].every((name) => gone(view, name, 1)),
  },
  {
    id: 'cards-for-a-cost',
    goal: 'Cast Force of Vigor for a green card from your hand and destroy Sol Ring and Smothering Tithe.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseOption', 'ChooseTargets', 'ChooseCards'],
    table: duel({ hand: ['Force of Vigor', 'Giant Growth'], battlefield: ['Forest*4'] }, rich),
    steps: [
      'hand Force of Vigor',
      'button Cast for*',
      'card Sol Ring @1',
      'card Smothering Tithe @1',
      'button Confirm targets*',
      PAY,
      'pass',
    ],
    fewest: { clicks: 5, questions: 3 },
    done: ({ view }) => gone(view, 'Sol Ring', 1) && gone(view, 'Smothering Tithe', 1),
  },
  {
    id: 'search-a-large-library',
    goal: "Cast Green Sun's Zenith for X = 5 and put Acidic Slime from your library onto the battlefield.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseNumber', 'PayMana', 'ChooseCards'],
    table: duel({ hand: ["Green Sun's Zenith"], battlefield: ['Forest*6'], library }, rich),
    steps: [
      "hand Green Sun's Zenith",
      'button 5*|css [data-number="5"]',
      PAY,
      'pick Acidic Slime',
      'button Confirm*',
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => on(view, 'Acidic Slime', 0).length === 1,
  },
  {
    id: 'land-for-lands',
    goal: 'Cast Springbloom Druid, sacrifice a Forest and find a Forest and an Island.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'YesNo', 'ChooseCards'],
    table: duel({ hand: ['Springbloom Druid'], battlefield: ['Forest*3'], library }),
    steps: ['hand Springbloom Druid', PAY, 'card Forest @0', 'pick Forest', 'pick Island', 'button Confirm*'],
    fewest: { clicks: 5, questions: 3 },
    done: ({ view }) => on(view, 'Island', 0).length === 1 && on(view, 'Forest', 0).length === 3,
  },
  {
    id: 'creature-for-a-search',
    goal: 'Use Birthing Pod: sacrifice Centaur Courser and find Bloodbraid Elf.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Forest'],
      battlefield: ['Forest*3', 'Birthing Pod', 'Grizzly Bears', 'Centaur Courser'],
      library,
    }),
    steps: ['card Birthing Pod @0', 'card Centaur Courser @0', PAY, 'pick Bloodbraid Elf', 'button Confirm*'],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => on(view, 'Bloodbraid Elf', 0).length === 1 && gone(view, 'Centaur Courser', 0),
  },
  {
    id: 'discard-two-to-cast',
    goal: 'Cast Cathartic Reunion and discard Forest and Opt for it.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseCards', 'PayMana'],
    table: duel({
      hand: ['Cathartic Reunion', 'Forest', 'Hill Giant', 'Opt'],
      battlefield: ['Mountain*2'],
      library,
    }),
    steps: ['hand Cathartic Reunion', 'hand Forest', 'hand Opt', PAY, 'pass'],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => inYard(view, 'Forest') && inYard(view, 'Opt') && inYard(view, 'Cathartic Reunion'),
  },
  {
    id: 'targets-of-one-kind',
    goal: 'Cast Ghostly Flicker and aim it at Solemn Simulacrum and Mulldrifter.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Ghostly Flicker'], battlefield: ['Island*3', 'Solemn Simulacrum', 'Mulldrifter'] },
      rich,
    ),
    steps: ['hand Ghostly Flicker', 'card Solemn Simulacrum @0', 'card Mulldrifter @0', PAY],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) =>
      view.objects.some((one) => one.name === 'Ghostly Flicker' && one.zone === 'Stack') ||
      inYard(view, 'Ghostly Flicker'),
  },
  {
    id: 'up-to-two-targets',
    goal: 'Cast Rishkar, Peema Renegade and put a +1/+1 counter on Grizzly Bears and on Centaur Courser.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseTargets'],
    table: duel({
      hand: ['Rishkar, Peema Renegade'],
      battlefield: ['Forest*3', 'Grizzly Bears', 'Centaur Courser', 'Hill Giant'],
    }),
    steps: [
      'hand Rishkar, Peema Renegade',
      PAY,
      'card Grizzly Bears @0',
      'card Centaur Courser @0',
      'button Confirm*',
      'pass',
    ],
    fewest: { clicks: 5, questions: 2 },
    done: ({ view }) => on(view, 'Centaur Courser', 0)[0]?.power === 4,
  },
  {
    id: 'a-counter-more-of-each',
    goal: 'Use Contagion Engine and give a counter more to Grizzly Bears and to Centaur Courser.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseCards', 'ChooseTargets'],
    table: duel({
      hand: ['Forest'],
      battlefield: [
        'Forest*4',
        'Contagion Engine',
        { card: 'Grizzly Bears', counters: [['+1/+1', 1]] },
        { card: 'Centaur Courser', counters: [['+1/+1', 1]] },
      ],
    }),
    steps: [
      'card Contagion Engine @0',
      PAY,
      'card Grizzly Bears @0',
      'card Centaur Courser @0',
      'button Confirm*',
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ answers }) => answers.length > 2,
  },
]
