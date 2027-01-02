/**
 * The abilities a Commander table meets that ask more than one thing (docs/ui-abilities.md), each with the most played
 * card that has it. Shaped as the flows of `table.mjs`.
 */
import { castAt } from '../lib/table.mjs'
import { bo, duel, four, gone, last, life, on, tapped } from './told.mjs'

/** The commits that changed how a kind is answered. */
const PRESSED_ON_THE_BOARD = '4f76190bc'
const GIFT_IN_ONE_PRESS = '4f76190bc'
const ONE_MODE_ANSWERS = '4f76190bc'
/** A search asks for the places of its cards with the cards. */
const PLACES_ASKED = 'ac4b1da1d'
/** A cost paid many times asks for its cards at once, a search of two places opens both. */
const ONE_QUESTION = '3a697d3e4'
const TARGET_KEPT = '4f76190bc'

const rich = {
  hand: ['Forest*3'],
  battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears', 'Sol Ring', 'Smothering Tithe'],
}
/** A payment with one way makes itself: it is a press only while the app asks for it. */
const PAY = 'owed button Confirm payment'
/** A phone folds the own lands away. */
const LANDS = 'css button[aria-label^="Show You"][aria-label*="lands"]'
const line = (n) => `css [data-slot=ability-chooser] [role=menuitem] >> nth=${n - 1}`
const votes = [{ on: 'ChooseCards', answer: (options) => ({ ChooseCards: options.from.slice(0, 1) }) }]

/**
 * A flow whose choice of one permanent is pressed on the board: with a Confirm after it (on a phone in a window over the
 * board), then without.
 */
const pressed = (before, choice, after = []) => [
  {
    name: 'chosen, then confirmed',
    until: PRESSED_ON_THE_BOARD,
    steps: [...before, choice, 'button Confirm*', ...after],
    touch: [
      ...before,
      `${choice.replace(/^card /, 'pick ').replace(/ @\d+$/, '')} until button Confirm*`,
      'button Confirm*',
      ...after,
    ],
  },
  { name: 'the press answers', since: PRESSED_ON_THE_BOARD, steps: [...before, choice, ...after] },
]

export const ABILITIES = [
  {
    id: 'vote-permanent',
    goal: "Cast Council's Judgment and vote for Centaur Courser.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: four({ hand: ["Council's Judgment"], battlefield: ['Plains*3'] }, rich),
    across: { 1: votes, 2: votes, 3: votes },
    // Three boards are not on a phone's screen together, so the window stays there.
    ways: pressed(["hand Council's Judgment", PAY], 'card Centaur Courser @1', ['pass']).map((way) => ({
      ...way,
      touch: way.touch ?? ["hand Council's Judgment", PAY, 'pick Centaur Courser', 'pass'],
    })),
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'sacrifice-and-return',
    goal: 'Return Serra Angel and Craw Wurm from your graveyard with Victimize. Sacrifice Grizzly Bears for it.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Victimize'],
      graveyard: ['Hill Giant', 'Serra Angel', 'Craw Wurm'],
      battlefield: ['Swamp*3', 'Spellskite', 'Grizzly Bears'],
    }),
    ways: pressed(
      ['hand Victimize', 'pick Serra Angel', 'pick Craw Wurm', PAY, 'button Resolve*'],
      'card Grizzly Bears @0',
      ['pass'],
    ),
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) =>
      ['Serra Angel', 'Craw Wurm'].every((name) => on(view, name, 0).length === 1) &&
      gone(view, 'Grizzly Bears', 0),
  },
  {
    id: 'enter-as-a-copy',
    goal: "Cast Phyrexian Metamorph and have it enter as a copy of Bo's Centaur Courser.",
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({ hand: ['Phyrexian Metamorph'], battlefield: ['Island*4', 'Grizzly Bears'] }, rich),
    ways: pressed(['hand Phyrexian Metamorph', PAY], 'card Centaur Courser @1', ['pass']),
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Centaur Courser', 0).length === 1,
  },
  {
    id: 'search-two-places',
    goal: 'Cast Cultivate: find a Forest and an Island, put the Forest onto the battlefield and the Island into your hand.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Cultivate'],
      battlefield: ['Forest*3'],
      library: ['Forest*4', 'Island*3', 'Swamp*3', 'Craw Wurm*5', 'Plains*4'],
    }),
    ways: [
      {
        name: 'the cards, then their places',
        until: PLACES_ASKED,
        steps: [
          'hand Cultivate',
          PAY,
          'pick Forest',
          'pick Island',
          'button Confirm*',
          'pick Forest until button Confirm*',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'the cards with their places',
        since: PLACES_ASKED,
        steps: ['hand Cultivate', PAY, 'pick Forest', 'pick Island', 'button Confirm*', 'pass'],
      },
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => on(view, 'Forest', 0).length === 4 && gone(view, 'Island', 0),
  },
  {
    id: 'cost-many-times',
    goal: 'Cast Plumb the Forbidden and sacrifice Grizzly Bears and Hill Giant for it.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseNumber', 'ChooseCards', 'PayMana'],
    table: duel({
      hand: ['Plumb the Forbidden'],
      battlefield: ['Swamp*2', 'Grizzly Bears', 'Hill Giant', 'Serra Angel'],
    }),
    ways: [
      {
        name: 'how often, then a creature each time',
        until: ONE_QUESTION,
        steps: [
          'hand Plumb the Forbidden',
          'button 2',
          'card Grizzly Bears @0',
          'card Hill Giant @0',
          'pass',
        ],
      },
      {
        name: 'the creatures',
        since: ONE_QUESTION,
        steps: [
          'hand Plumb the Forbidden',
          'card Grizzly Bears @0',
          'card Hill Giant @0',
          'button Confirm*',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => gone(view, 'Grizzly Bears', 0) && gone(view, 'Hill Giant', 0),
  },
  {
    id: 'search-either-place',
    goal: 'Cast Finale of Devastation with X 4 and put Hill Giant onto the battlefield.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseNumber', 'PayMana', 'ChooseOption', 'ChooseCards'],
    table: duel({
      hand: ['Finale of Devastation'],
      battlefield: ['Forest*6'],
      library: ['Hill Giant', 'Grizzly Bears*4', 'Forest*9'],
    }),
    ways: [
      {
        name: 'the places, then the card',
        until: ONE_QUESTION,
        steps: [
          'hand Finale of Devastation',
          'button 4, total*',
          'button Library and graveyard*',
          'pick Hill Giant',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'the card, both places open',
        since: ONE_QUESTION,
        steps: [
          'hand Finale of Devastation',
          'button 4, total*',
          'pick Hill Giant',
          'button Confirm*',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => on(view, 'Hill Giant', 0).length === 1,
  },
  {
    id: 'copy-new-target',
    goal: "Bo casts Lightning Bolt at your Serra Angel. Copy it with Narset's Reversal and aim the copy at Bo.",
    asks: /land|cast|play|respond|bolt/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana', 'YesNo'],
    table: duel(
      { hand: ["Narset's Reversal", 'Opt'], battlefield: ['Island*2', 'Serra Angel'] },
      { ...bo, hand: ['Lightning Bolt'], battlefield: ['Mountain*2', 'Centaur Courser'] },
      { at: [6, 1, 'Main1'] },
    ),
    across: { 1: castAt('Lightning Bolt', 'Serra Angel') },
    ways: [
      {
        name: 'asked whether, then which',
        until: TARGET_KEPT,
        steps: [
          "hand Narset's Reversal",
          'css [data-candidate]',
          PAY,
          'css [data-answer=yes]',
          'player 1',
          'pass',
        ],
      },
      {
        name: 'asked which, or the one it has',
        since: TARGET_KEPT,
        steps: ["hand Narset's Reversal", 'css [data-candidate]', PAY, 'player 1', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => life(view, 1) === 17,
  },
  {
    id: 'gift',
    goal: "Cast Dawn's Truce and promise Bo a card as the gift.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseCosts', 'PayMana'],
    table: four({ hand: ["Dawn's Truce"], battlefield: ['Plains*2', 'Serra Angel'] }),
    ways: [
      {
        name: 'taken, then confirmed',
        until: GIFT_IN_ONE_PRESS,
        steps: ["hand Dawn's Truce", 'button Gift a card to player 2*', 'button Confirm costs', PAY, 'pass'],
      },
      {
        name: 'a line for each opponent',
        since: GIFT_IN_ONE_PRESS,
        steps: ["hand Dawn's Truce", 'button Gift a card to Bo*', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view, answers }) =>
      last(answers, 'ChooseCosts')?.Costs?.length === 1 && on(view, 'Plains', 0).every(tapped),
  },
  {
    id: 'up-to-one-mode',
    goal: "Cast Opt. Use Hullbreaker Horror to return Bo's Centaur Courser to their hand.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseMode', 'ChooseTargets'],
    table: duel({ hand: ['Opt'], battlefield: ['Island*3', 'Hullbreaker Horror'] }, rich),
    ways: [
      {
        name: 'chosen, then confirmed',
        until: ONE_MODE_ANSWERS,
        steps: [
          'hand Opt',
          PAY,
          'button Return target nonland*',
          'button Confirm modes',
          'card Centaur Courser @1',
          'pass',
        ],
      },
      {
        name: 'the press answers',
        since: ONE_MODE_ANSWERS,
        steps: ['hand Opt', PAY, 'button Return target nonland*', 'card Centaur Courser @1', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'foretell',
    goal: 'Exile Delayed Blast Fireball from your hand for {2}, so that you can cast it for less on a later turn.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Delayed Blast Fireball'], battlefield: ['Mountain*4'] }),
    steps: ['hand Delayed Blast Fireball', line(2), PAY],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => view.objects.some((one) => one.zone === 'Exile' && one.owner === 0),
  },
  {
    id: 'suspend',
    goal: 'Suspend Search for Tomorrow for one green mana.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Search for Tomorrow'], battlefield: ['Forest*3'] }),
    steps: ['hand Search for Tomorrow', line(2), PAY],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => view.objects.some((one) => one.zone === 'Exile' && one.owner === 0),
  },
  {
    id: 'station',
    goal: 'Put charge counters on Adagia, Windswept Bastion by tapping Centaur Courser.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseCards'],
    table: duel({
      battlefield: ['Plains*4', 'Adagia, Windswept Bastion', 'Grizzly Bears', 'Centaur Courser'],
    }),
    ways: [
      {
        name: 'on a phone in a window',
        until: PRESSED_ON_THE_BOARD,
        steps: ['card Adagia', line(1), 'card Centaur Courser @0', 'pass'],
        touch: [LANDS, 'card Adagia', line(1), 'pick Centaur Courser', 'pass'],
      },
      {
        name: 'on the board',
        since: PRESSED_ON_THE_BOARD,
        steps: ['card Adagia', line(1), 'card Centaur Courser @0', 'pass'],
        touch: [LANDS, 'card Adagia', line(1), 'card Centaur Courser @0', 'pass'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) =>
      on(view, 'Adagia, Windswept Bastion', 0).some((one) => one.counters?.some(([, count]) => count === 3)),
  },
  {
    id: 'mutate',
    goal: "Mutate Gemrazer onto your Centaur Courser, put it on top, and destroy Bo's Sol Ring.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseOption', 'ChooseTargets', 'PayMana', 'YesNo'],
    table: duel({ hand: ['Gemrazer'], battlefield: ['Forest*4', 'Grizzly Bears', 'Centaur Courser'] }, rich),
    steps: [
      'hand Gemrazer',
      'button Mutate*',
      'card Centaur Courser @0',
      PAY,
      'css [data-answer=yes]',
      'card Sol Ring @1',
      'pass',
    ],
    fewest: { clicks: 5, questions: 5 },
    done: ({ view }) => gone(view, 'Sol Ring', 1) && on(view, 'Gemrazer', 0).length === 1,
  },
  {
    id: 'spree',
    goal: "Cast Requisition Raid and destroy both Bo's Sol Ring and Smothering Tithe.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Requisition Raid'], battlefield: ['Plains*4', 'Serra Angel'] }, rich),
    steps: [
      'hand Requisition Raid',
      'button Destroy target artifact*',
      'button Destroy target enchantment*',
      'button Confirm modes',
      'card Sol Ring @1',
      'card Smothering Tithe @1',
      PAY,
      'pass',
    ],
    fewest: { clicks: 6, questions: 5 },
    done: ({ view }) => gone(view, 'Sol Ring', 1) && gone(view, 'Smothering Tithe', 1),
  },
  {
    id: 'creature-type',
    goal: 'Cast Roaming Throne and choose the creature type Elf for it.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseOption'],
    table: duel({ hand: ['Roaming Throne', 'Llanowar Elves'], battlefield: ['Forest*4', 'Llanowar Elves'] }),
    steps: ['hand Roaming Throne', PAY, 'button Elf', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Roaming Throne', 0).length === 1,
  },
  {
    id: 'piles',
    goal: 'Cast Fact or Fiction. Bo splits the cards: take the pile with Serra Angel and Lightning Bolt.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'YesNo'],
    table: duel(
      {
        hand: ['Fact or Fiction'],
        battlefield: ['Island*4'],
        library: ['Opt', 'Hill Giant', 'Forest', 'Lightning Bolt', 'Serra Angel', 'Island*20'],
      },
      bo,
    ),
    across: {
      1: [{ on: 'ChooseCards', answer: (options) => ({ ChooseCards: options.from.slice(0, 2) }) }],
    },
    // The revealed cards rest on the table before Bo may split them.
    comes: 30000,
    steps: ['hand Fact or Fiction', PAY, 'css [data-answer=yes]', 'pass'],
    fewest: { clicks: 3, questions: 3 },
    done: ({ answers }) => last(answers, 'YesNo') === true,
  },
  {
    id: 'mana-of-many-colors',
    goal: 'Tap Birds of Paradise for red mana, then cast Hill Giant with it.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Hill Giant', 'Grizzly Bears'],
      battlefield: ['Birds of Paradise', 'Mountain*3'],
    }),
    steps: ['card Birds of Paradise', 'button Add red mana', 'hand Hill Giant', PAY, 'pass'],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => on(view, 'Hill Giant', 0).length === 1,
  },
]
