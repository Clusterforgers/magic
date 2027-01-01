/**
 * The flows at the table: real server games from the cards named here.
 *
 * `goal` is what a player is told, `asks` what the first screen asks of them (for the readers), `weight` how often the
 * case comes up (3 every turn, 2 most games, 1 rarely), `kinds` the questions it meets, `fewest` the presses and
 * questions the rules leave a player who has made up their mind (docs/ui-measure.md, Fewest).
 */
import {
  activate,
  aimAtNewest,
  always,
  attackAll,
  attackSeat,
  attackWith,
  blockAll,
  castAt,
  choose,
} from '../lib/table.mjs'
import { ABILITIES } from './abilities.mjs'
import { ASKS, BESIDE_HAND, SHARES_ANSWER } from './asks.mjs'
import { LATE } from './late.mjs'
import { MANA } from './mana.mjs'
import { ONCE } from './once.mjs'
import { OPTIONS } from './options.mjs'
import { paidAtOnce } from './paid.mjs'
import { READING } from './reading.mjs'
import { SIGHT } from './sight.mjs'
import { bo, duel, four, gone, last, life, on, tapped } from './told.mjs'

/** Two-Headed Giant: you and Cy against Bo and Di. */
const heads = (you, at) => ({
  seats: [
    you,
    { hand: ['Forest'], battlefield: ['Forest*2'] },
    { hand: ['Forest'], battlefield: ['Forest*2', 'Grizzly Bears'] },
    { hand: ['Forest'], battlefield: ['Forest*2'] },
  ],
  house_rules: { teams: { mode: 'two_headed_giant', seats: [0, 1, 0, 1] } },
  ...(at === undefined ? {} : { at }),
})
/** Six players, each for themselves; the others hold lands. */
const six = (you, at) => ({
  seats: [you, ...Array.from({ length: 5 }, () => ({ hand: ['Forest'], battlefield: ['Forest*2'] }))],
  ...(at === undefined ? {} : { at }),
})
/** A duel in its middle, with cards in both graveyards. */
const WATCHED = {
  seats: [
    { hand: ['Forest*3'], battlefield: ['Forest*4', 'Centaur Courser'], graveyard: ['Giant Growth'] },
    { hand: ['Swamp*2'], battlefield: ['Swamp*4', 'Dregscape Zombie'], graveyard: ['Doom Blade', 'Swamp'] },
  ],
}
const attacking = (...names) => ({ 1: [attackWith(...names)] })
const THEIR_ATTACK = [6, 1, 'BeginCombat']
const OWN_COMBAT = [5, 0, 'BeginCombat']

/** The commit from which a phone's dock holds "End turn" itself on the seat's own turn. */
const END_TURN_OUT = '5a953fb7c'
/** The commit from which a spectator chooses whose side they watch from. */
const SIDES = '74907b6fc'
/** The commit from which a press in the top bar shows the table an emoji. */
const ONE_PRESS_REACTS = '74907b6fc'

/** The commit from which a payment taps a land with an ability of its own last and a line names the whole cost. */
const SPARED = '76b466c07'

/** The commit from which a pod names the cards of its piles that can be used, and a press there uses them. */
const PILES_READ = 'fdfb4a003'
/** The commit from which a press on a commander damage chip says whose damage it is. */
const DAMAGE_SAID = 'fdfb4a003'

/** The commit from which players give feedback. */
const FEEDBACK = 'e3fa215da'

const shown = async (page, selector, words) =>
  (await page.locator(selector).filter({ hasText: words, visible: true }).count()) > 0

/** Three presses that carry the fourth card of an arrangement to the front. */
const UP = Array.from({ length: 3 }, () => 'button Move Serra Angel up')

const FLOWS = [
  // The opening
  {
    id: 'keep-hand',
    goal: 'This opening hand is good. Keep it.',
    asks: /keep|mulligan|opening hand/i,
    weight: 2,
    kinds: ['Mulligan'],
    table: duel(
      { library: ['Forest*3', 'Grizzly Bears*2', 'Llanowar Elves', 'Giant Growth', 'Forest*20'] },
      { library: ['Forest*30'] },
      { opening: true },
    ),
    steps: ['button Keep'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'Mulligan') === 'Keep',
  },
  {
    id: 'mulligan',
    goal: 'This opening hand has no land. Take a new hand, keep that one, and give up a Forest for it.',
    asks: /keep|mulligan|opening hand|new hand/i,
    weight: 2,
    kinds: ['Mulligan', 'BottomCards'],
    table: duel(
      { library: ['Craw Wurm*7', 'Forest*53'] },
      { library: ['Forest*30'] },
      { opening: true, seed: 3 },
    ),
    steps: ['button Mulligan', 'button Keep', 'hand Forest', 'button Confirm*'],
    fewest: { clicks: 3, questions: 3 },
    done: ({ answers }) => last(answers, 'BottomCards')?.length === 1,
  },
  // Lands, spells and paying
  {
    id: 'play-land',
    goal: 'Play the Forest from your hand.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority'],
    table: duel({ hand: ['Forest', 'Craw Wurm'], battlefield: ['Forest*3'] }),
    steps: ['hand Forest'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Forest', 0).length === 4,
  },
  {
    id: 'cast-creature',
    goal: 'Cast Grizzly Bears with your two Forests and get it onto the battlefield.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Grizzly Bears', 'Craw Wurm'], battlefield: ['Forest*2'] }),
    steps: ['hand Grizzly Bears', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Grizzly Bears', 0).length === 1,
  },
  {
    id: 'cast-keep-island',
    goal: 'Cast Hill Giant, but keep your Island untapped for later.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Hill Giant', 'Opt'], battlefield: ['Mountain*4', 'Island'] }),
    steps: ['hand Hill Giant', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Hill Giant', 0).length === 1 && !on(view, 'Island', 0).some(tapped),
  },
  {
    id: 'cast-choose-lands',
    goal: 'Cast Hill Giant with your three Islands and one Mountain. Leave the other Mountains untapped.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Hill Giant', 'Lightning Bolt'], battlefield: ['Mountain*3', 'Island*3'] }),
    ways: [
      {
        name: 'the payment asked for',
        until: '6418f6236',
        steps: [
          'hand Hill Giant',
          'card Island #1',
          'card Island #2',
          'card Island #3',
          'card Mountain #1',
          'button Confirm*',
          'pass',
        ],
        touch: [
          'hand Hill Giant',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Tap a Mountain*|Tap Mountain*',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'the payment laid out',
        since: '6418f6236',
        steps: ['hand Hill Giant', 'card Mountain #1', 'card Island #3', 'button Confirm*', 'pass'],
        touch: [
          'hand Hill Giant',
          'button Clear*',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Tap a Mountain*|Tap Mountain*',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'the payment laid out, changed by one press',
        since: '6418f6236',
        steps: ['hand Hill Giant', 'card Mountain #1', 'card Island #3', 'button Confirm*', 'pass'],
        // The third Island takes the place of the Mountain that pays too much.
        touch: [
          'hand Hill Giant',
          'button Tap a Island*|Tap an Island*|Tap Island*',
          'button Confirm*',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 5, questions: 2 },
    done: ({ view }) =>
      on(view, 'Hill Giant', 0).length === 1 && on(view, 'Mountain', 0).filter(tapped).length === 1,
  },
  {
    id: 'removal',
    goal: "Destroy Bo's Centaur Courser with Doom Blade. Pay with your lands.",
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Doom Blade', 'Swamp'], battlefield: ['Swamp*3', 'Dregscape Zombie'] }),
    steps: ['hand Doom Blade', 'card Centaur Courser @1', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'removal-crowded',
    goal: "Destroy Bo's Serra Angel with Doom Blade. Pay with your lands.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Doom Blade', 'Forest'], battlefield: ['Swamp*3', 'Grizzly Bears*3', 'Llanowar Elves*3'] },
      {
        battlefield: ['Island*3', 'Serra Angel', 'Centaur Courser*2', 'Craw Wurm*3', 'Hill Giant*3'],
      },
    ),
    ways: [
      {
        name: 'the window of pictures',
        until: '0622295d4',
        steps: ['hand Doom Blade', 'pick Serra Angel', 'button Confirm*', 'pass'],
      },
      {
        name: 'on the table',
        since: '0622295d4',
        steps: ['hand Doom Blade', 'card Serra Angel @1', 'button Confirm*', 'pass'],
        // On a phone the boards do not show all of the targets, so the window holds them.
        touch: ['hand Doom Blade', 'pick Serra Angel', 'button Confirm*', 'pass'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Serra Angel', 1),
  },
  {
    id: 'burn-player',
    goal: 'Deal 3 damage to Bo with Lightning Bolt.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Lightning Bolt', 'Hill Giant'], battlefield: ['Mountain'] }),
    steps: ['hand Lightning Bolt', 'player 1', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => life(view, 1) === 17,
  },
  {
    id: 'two-targets',
    goal: "Tap Bo's Hill Giant and Centaur Courser with A Good Day to Pie.",
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['A Good Day to Pie', 'Plains'], battlefield: ['Plains*3', 'Silvercoat Lion'] },
      { battlefield: ['Forest*4', 'Centaur Courser', 'Hill Giant', 'Grizzly Bears', 'Llanowar Elves'] },
    ),
    steps: [
      'hand A Good Day to Pie',
      'card Hill Giant @1',
      'card Centaur Courser @1',
      'button Confirm*',
      'pass',
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) => ['Hill Giant', 'Centaur Courser'].every((name) => on(view, name, 1).some(tapped)),
  },
  {
    id: 'burn-one-of-three',
    goal: 'Deal 3 damage to Di with Lightning Bolt.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: four({ hand: ['Lightning Bolt', 'Hill Giant'], battlefield: ['Mountain*3'] }),
    ways: [
      {
        name: 'the player on the table',
        steps: ['hand Lightning Bolt', 'player 3', 'button Confirm*', 'pass'],
      },
      {
        name: 'the player among the answers',
        since: '1647ade9a',
        steps: ['hand Lightning Bolt', 'player 3', 'button Confirm*', 'pass'],
        touch: ['hand Lightning Bolt', 'button Di', 'button Confirm*', 'pass'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => life(view, 3) === 17,
  },
  {
    id: 'steal',
    goal: "Steal Bo's 4/5 with Control Magic and pay for it with your lands.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Control Magic', 'Island'], battlefield: ['Island*5', 'Silvercoat Lion'] },
      { battlefield: ['Mountain*5', 'Earth Elemental', 'Hill Giant', 'Goblin Piker'] },
    ),
    steps: ['hand Control Magic', 'card Earth Elemental @1', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Earth Elemental', 0).length === 1,
  },
  {
    id: 'two-colors',
    goal: 'Cast Serra Angel. You have plenty of lands.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Serra Angel', 'Opt', 'Plains'],
      battlefield: ['Plains*4', 'Island*4', 'Silvercoat Lion'],
    }),
    steps: ['hand Serra Angel', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Serra Angel', 0).length === 1,
  },
  {
    id: 'commander-cast',
    goal: 'Cast your commander, Giada, Font of Hope.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: {
      format: 'commander',
      seats: [
        { hand: ['Plains', 'Serra Angel'], battlefield: ['Plains*3'], commanders: ['Giada, Font of Hope'] },
        bo,
        { battlefield: ['Island*3', 'Silvercoat Lion'] },
        { battlefield: ['Mountain*3', 'Goblin Piker'] },
      ],
    },
    steps: ['hand Giada', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Giada, Font of Hope', 0).length === 1,
  },
  {
    id: 'commander-return',
    goal: 'Your commander, Giada, died to Doom Blade. Put it back in the command zone.',
    asks: /command zone/i,
    weight: 2,
    kinds: ['YesNo'],
    table: {
      format: 'commander',
      seats: [
        { hand: ['Plains'], battlefield: ['Plains*3'], commanders: ['Giada, Font of Hope'] },
        { hand: ['Doom Blade'], battlefield: ['Swamp*2'] },
        { battlefield: ['Island*3'] },
        { battlefield: ['Mountain*3'] },
      ],
    },
    lead: { until: { kind: 'YesNo' }, lines: castAt('Giada, Font of Hope') },
    across: { 1: castAt('Doom Blade', 'Giada, Font of Hope') },
    steps: ['button Yes*|Return*|Command zone*'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'YesNo') === true,
  },
  // Choices of a spell
  {
    id: 'modal-spell',
    goal: 'Use Boros Charm to deal 4 damage to Bo.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: duel({
      hand: ['Boros Charm', 'Hill Giant'],
      battlefield: ['Mountain', 'Plains', 'Silvercoat Lion'],
    }),
    steps: ['hand Boros Charm', 'row 4 damage', 'player 1', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => life(view, 1) === 16,
  },
  {
    id: 'x-spell',
    goal: "Kill Bo's Centaur Courser with a Blaze for exactly 3.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseNumber', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Blaze', 'Mountain'], battlefield: ['Mountain*6'] }),
    ways: [
      {
        name: 'as before',
        until: '6418f6236',
        steps: [
          'hand Blaze',
          'button More',
          'button More',
          'button More',
          'button Choose 3',
          'card Centaur Courser @1',
          'button Pay for me',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'a button for each number',
        since: '6418f6236',
        steps: ['hand Blaze', 'button 3, total cost*', 'card Centaur Courser @1', 'button Confirm*', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ answers, view }) =>
      last(answers, 'ChooseNumber')?.Number === 3 && gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'remove-counters',
    goal: 'Use Ensign Harry Kim to draw a card. Pay with one +1/+1 counter of Grizzly Bears and one of Llanowar Elves.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'RemoveCounters', 'PayMana'],
    table: duel({
      hand: ['Forest'],
      library: ['Forest*3'],
      battlefield: [
        'Forest*3',
        'Ensign Harry Kim, Operations',
        { card: 'Grizzly Bears', counters: [['+1/+1', 2]] },
        { card: 'Llanowar Elves', counters: [['+1/+1', 1]] },
      ],
    }),
    steps: [
      'card Ensign Harry Kim, Operations',
      'card Grizzly Bears @0',
      'card Llanowar Elves @0',
      'button Remove 2 counters',
      'owed button Pay for me',
      'owed button Confirm*',
      'pass',
    ],
    touch: [
      'card Ensign Harry Kim, Operations',
      'button More for Grizzly Bears',
      'button More for Llanowar Elves',
      'button Remove 2 counters',
      'owed button Pay for me',
      'owed button Confirm*',
      'pass',
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ answers }) => JSON.stringify(last(answers, 'RemoveCounters')?.Removed) === '[1,1]',
  },
  {
    id: 'mana-ability-takes',
    goal: 'Cast Llanowar Elves with the mana of Springleaf Drum. Tap Centaur Courser for it and keep Grizzly Bears untapped.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Llanowar Elves'],
      battlefield: ['Springleaf Drum', 'Grizzly Bears', 'Centaur Courser'],
    }),
    steps: ['hand Llanowar Elves', 'button Confirm*', 'card Centaur Courser @0'],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) =>
      on(view, 'Centaur Courser', 0).every(tapped) && !on(view, 'Grizzly Bears', 0).some(tapped),
  },
  {
    id: 'divide-damage',
    goal: "Use Arc Lightning: 2 damage to Bo's Grizzly Bears and 1 to Bo's Llanowar Elves.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'DivideAmount', 'PayMana'],
    table: duel(
      { hand: ['Arc Lightning', 'Mountain'], battlefield: ['Mountain*3'] },
      { battlefield: ['Forest*4', 'Grizzly Bears', 'Llanowar Elves', 'Centaur Courser'] },
    ),
    ways: [
      {
        name: 'as before',
        until: '0c50dcf18',
        steps: [
          'hand Arc Lightning',
          'card Grizzly Bears @1',
          'card Llanowar Elves @1',
          'button Confirm*',
          'button Confirm*',
          'button Pay for me',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'targets and shares in one',
        since: '0c50dcf18',
        until: SHARES_ANSWER,
        steps: [
          'hand Arc Lightning',
          'card Grizzly Bears @1',
          'card Llanowar Elves @1',
          'card Grizzly Bears @1',
          'button Confirm*',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'the last share answers',
        since: SHARES_ANSWER,
        steps: [
          'hand Arc Lightning',
          'card Grizzly Bears @1',
          'card Llanowar Elves @1',
          'card Grizzly Bears @1',
          'button Confirm*',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => gone(view, 'Grizzly Bears', 1) && gone(view, 'Llanowar Elves', 1),
  },
  {
    id: 'kicker',
    goal: "Kill Bo's 4/4 Serra Angel with Burst Lightning. Pay the extra cost (kicker) so that it deals 4.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseCosts', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Burst Lightning', 'Mountain'], battlefield: ['Mountain*5'] },
      { battlefield: ['Plains*5', 'Serra Angel', 'Silvercoat Lion'] },
    ),
    ways: [
      {
        name: 'as before',
        until: '6418f6236',
        steps: [
          'hand Burst Lightning',
          'row Kicker',
          'button Confirm*',
          'card Serra Angel @1',
          'button Pay for me',
          'button Confirm*',
          'pass',
        ],
      },
      {
        name: 'a press on the cost answers',
        since: '6418f6236',
        until: SPARED,
        steps: ['hand Burst Lightning', 'row Kicker', 'card Serra Angel @1', 'button Confirm*', 'pass'],
      },
      {
        name: 'the line names the whole cost',
        since: SPARED,
        steps: ['hand Burst Lightning', 'row With kicker', 'card Serra Angel @1', 'button Confirm*', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => gone(view, 'Serra Angel', 1),
  },
  {
    id: 'spare-creature-land',
    goal: 'Cast Grizzly Bears. Keep Mutavault untapped: it can become a creature and block.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Grizzly Bears', 'Hill Giant'],
      battlefield: ['Forest', 'Mutavault', 'Mountain'],
    }),
    ways: [
      {
        name: 'the payment taken as laid out',
        since: SPARED,
        steps: ['hand Grizzly Bears', 'button Confirm*', 'pass'],
      },
      {
        name: 'Mutavault taken out of the payment',
        until: SPARED,
        steps: ['hand Grizzly Bears', 'card Mutavault @0', 'card Mountain @0', 'button Confirm*', 'pass'],
        touch: [
          'hand Grizzly Bears',
          'button Clear*',
          'button Tap a Forest*|Tap Forest*',
          'button Tap a Mountain*|Tap Mountain*',
          'button Confirm*',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Grizzly Bears', 0).length === 1 && !on(view, 'Mutavault', 0).some(tapped),
  },
  {
    id: 'enters-color',
    goal: "Cast Painter's Servant and choose blue for it.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseOption'],
    table: duel({ hand: ["Painter's Servant", 'Hill Giant'], battlefield: ['Island*2'] }),
    steps: ["hand Painter's Servant", 'button Pay for me', 'button Confirm*', 'button Blue*'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, "Painter's Servant", 0).some((one) => one.chosen?.Color === 'Blue'),
  },
  {
    id: 'sacrifice-cost',
    goal: 'Cast Village Rites and sacrifice your Llanowar Elves for it.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseCards', 'PayMana'],
    table: duel({
      hand: ['Village Rites', 'Swamp'],
      battlefield: ['Swamp*2', 'Llanowar Elves', 'Centaur Courser'],
    }),
    ways: [
      {
        name: 'the payment asked for',
        until: '6418f6236',
        steps: [
          'hand Village Rites',
          'card Llanowar Elves @0',
          'button Confirm*',
          'button Pay for me',
          'button Confirm*',
        ],
        touch: [
          'hand Village Rites',
          'pick Llanowar Elves until button Confirm*',
          'button Confirm*',
          'button Pay for me',
          'button Confirm*',
        ],
      },
      {
        name: 'the payment laid out',
        since: '6418f6236',
        until: '1647ade9a',
        steps: ['hand Village Rites', 'card Llanowar Elves @0', 'button Confirm*'],
        touch: ['hand Village Rites', 'pick Llanowar Elves', 'pick Llanowar Elves', 'button Confirm*'],
      },
      {
        name: 'the first press on a phone picks',
        since: '1647ade9a',
        until: '4f76190bc',
        steps: ['hand Village Rites', 'card Llanowar Elves @0', 'button Confirm*'],
        touch: ['hand Village Rites', 'pick Llanowar Elves', 'button Confirm*'],
      },
      {
        name: 'pressed on the board of a phone too',
        since: '4f76190bc',
        steps: ['hand Village Rites', 'card Llanowar Elves @0', 'button Confirm*'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Llanowar Elves', 0) && !gone(view, 'Centaur Courser', 0),
  },
  {
    id: 'flashback',
    goal: 'Cast Faithless Looting from your graveyard and throw away your two Mountains.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'Discard'],
    table: duel({
      hand: ['Mountain*2'],
      battlefield: ['Mountain*3'],
      graveyard: ['Grizzly Bears', 'Faithless Looting', 'Hill Giant'],
      library: ['Hill Giant*2', 'Mountain*10'],
    }),
    ways: [
      {
        name: 'the list is closed by hand',
        until: '0220fba79',
        steps: [
          'button Graveyard* @0',
          'card Faithless Looting',
          'button Close',
          'button Pay for me',
          'button Confirm*',
          'hand Mountain',
          'hand Mountain #2',
          'button Confirm*',
        ],
      },
      {
        name: 'the list closes with the cast',
        since: '0220fba79',
        until: PILES_READ,
        steps: [
          'button Graveyard* @0',
          'card Faithless Looting',
          'button Confirm*',
          'hand Mountain',
          'hand Mountain #2',
          'button Confirm*',
        ],
      },
      {
        name: 'the pod names the card',
        since: PILES_READ,
        until: BESIDE_HAND,
        steps: [
          'css [data-seat="0"] :is([data-pile-card], [data-slot="pile-use"])[aria-label^="Faithless Looting"]',
          'button Confirm*',
          'hand Mountain',
          'hand Mountain #2',
          'button Confirm*',
        ],
      },
      {
        name: 'the card stands beside the hand',
        since: BESIDE_HAND,
        steps: [
          'hand Faithless Looting',
          'button Confirm*',
          'hand Mountain',
          'hand Mountain #2',
          'button Confirm*',
        ],
      },
    ],
    also: ['button Graveyard* @0'],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) =>
      view.objects.filter((one) => one.name === 'Mountain' && one.zone.Graveyard === 0).length === 2,
  },
  // What a seat's pod tells
  {
    id: 'why-no-life',
    goal: 'You cannot gain life. Find out which card does that.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority'],
    table: duel(
      { hand: ['Forest', 'Craw Wurm'], battlefield: ['Forest*3', 'Grizzly Bears'] },
      { battlefield: ['Swamp*2', 'Mountain*2', 'Everlasting Torment', 'Hill Giant'] },
    ),
    steps: ['css [data-seat="0"] [data-effect="CantGainLife"]'],
    also: ['card Everlasting Torment @1'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => shown(page, '[data-slot="mark-words"]', 'Everlasting Torment'),
  },
  {
    id: 'commander-damage',
    goal: "Find out how much damage Cy's commander has dealt to you.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority'],
    table: {
      format: 'commander',
      at: [5, 1, 'Main1'],
      seats: [
        { hand: ['Forest', 'Craw Wurm'], battlefield: ['Forest*3'] },
        { battlefield: ['Mountain*3'], commanders: ['Feldon, Ronom Excavator'] },
        { battlefield: ['Swamp*4'], commanders: ['Mirri the Cursed'] },
        { battlefield: ['Island*3'] },
      ],
    },
    across: {
      1: [...castAt('Feldon, Ronom Excavator'), attackSeat(0)],
      2: [...castAt('Mirri the Cursed'), attackSeat(0)],
    },
    lead: { until: { kind: 'Priority', step: 'Main1', own: true } },
    ways: [
      {
        name: 'the log tells each hit',
        until: DAMAGE_SAID,
        steps: ['tab Log'],
        touch: ['button Commands, log, chat and stack*', 'tab Log'],
      },
      {
        name: 'the chip says whose damage it is',
        since: DAMAGE_SAID,
        steps: ['css [data-seat="0"] [data-slot="commander-damage"][aria-label*="Mirri"]'],
      },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) =>
      shown(
        page,
        '[data-slot="mark-words"], [role="log"]',
        /commander damage.*Mirri|Mirri the Cursed deals 3/,
      ),
  },
  {
    id: 'graveyard-watch',
    goal: "Find the card in Bo's graveyard that Bo can still cast from there.",
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority'],
    table: duel(
      { hand: ['Forest', 'Craw Wurm'], battlefield: ['Forest*3'] },
      {
        ...bo,
        graveyard: ['Hill Giant', 'Faithless Looting', 'Doom Blade', 'Swamp', 'Goblin Piker', 'Craw Wurm'],
      },
    ),
    steps: ['button Graveyard* @1'],
    also: [
      'css [data-seat="1"] :is([data-pile-card], [data-slot="pile-use"])[aria-label^="Faithless Looting"]',
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => shown(page, '[role="dialog"], [data-slot="card-preview"]', 'Faithless Looting'),
  },
  // Libraries
  {
    id: 'scry-bottom',
    goal: 'Cast Opt. You have enough lands, so put the Island you look at on the bottom of your library.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'Scry'],
    table: duel({
      hand: ['Opt', 'Serra Angel'],
      battlefield: ['Island*3', 'Plains*2'],
      library: ['Island', 'Serra Angel', 'Plains*10'],
    }),
    steps: ['hand Opt', 'button Pay for me', 'button Confirm*', 'button Send Island*', 'button Confirm*'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ answers }) => last(answers, 'Scry')?.bottom?.length === 1,
  },
  {
    id: 'search-land',
    goal: 'Cast Rampant Growth and fetch a Swamp.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Rampant Growth', 'Murder'],
      battlefield: ['Forest*3'],
      library: ['Forest*6', 'Grizzly Bears*4', 'Swamp*2', 'Craw Wurm*3', 'Forest*6'],
    }),
    steps: ['hand Rampant Growth', 'button Pay for me', 'button Confirm*', 'pick Swamp', 'button Confirm*'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Swamp', 0).length === 1,
  },
  {
    id: 'order-top',
    goal: 'Cast Index and arrange the cards so that you draw Serra Angel next.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'OrderCards'],
    table: duel({
      hand: ['Index', 'Island'],
      battlefield: ['Island*2', 'Plains*3'],
      library: ['Island', 'Plains', 'Opt', 'Serra Angel', 'Island', 'Plains*10'],
    }),
    ways: [
      {
        name: 'the payment asked for, up step by step',
        until: '6418f6236',
        steps: ['hand Index', 'button Pay for me', 'button Confirm*', ...UP, 'button Confirm*'],
      },
      {
        name: 'up step by step',
        since: '6418f6236',
        until: '0622295d4',
        steps: ['hand Index', 'button Confirm*', ...UP, 'button Confirm*'],
      },
      {
        name: 'a press puts it first',
        since: '0622295d4',
        steps: ['hand Index', 'button Confirm*', 'button Put Serra Angel first', 'button Confirm*'],
      },
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ answers }) => last(answers, 'OrderCards') !== undefined,
  },
  // Triggers and questions of effects
  {
    id: 'may-trigger',
    goal: "Cast Reclamation Sage and use it to destroy Bo's Bonesplitter.",
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseTargets', 'YesNo'],
    table: duel(
      { hand: ['Reclamation Sage', 'Forest'], battlefield: ['Forest*3'] },
      { battlefield: ['Mountain*3', 'Bonesplitter', 'Hardened Scales', 'Hill Giant'] },
    ),
    ways: [
      {
        name: 'as before',
        until: '3c99d0338',
        steps: [
          'hand Reclamation Sage',
          'button Pay for me',
          'button Confirm*',
          'card Bonesplitter @1',
          'button Yes',
        ],
      },
      {
        name: 'yes is the verb',
        since: '3c99d0338',
        steps: ['hand Reclamation Sage', 'button Confirm*', 'card Bonesplitter @1', 'button Destroy'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Bonesplitter', 1),
  },
  {
    id: 'order-triggers',
    goal: 'Your two creatures trigger at once. Let Blood Artist happen first, then Zulaport Cutthroat.',
    asks: /order|trigger|first/i,
    weight: 1,
    kinds: ['OrderTriggers', 'ChooseTargets'],
    table: duel({
      hand: ['Swamp'],
      battlefield: ['Swamp*2', 'Zulaport Cutthroat', 'Blood Artist', 'Llanowar Elves', 'Goblin Bombardment'],
    }),
    lead: {
      until: { kind: 'OrderTriggers' },
      lines: [...activate('Goblin Bombardment', 0, 1), choose('Llanowar Elves')],
    },
    ways: [
      {
        name: 'on a phone pressed one after another',
        until: '4f76190bc',
        steps: ['button Confirm*'],
        touch: ['row Blood Artist', 'button Confirm*'],
      },
      { name: 'the default order laid out', since: '4f76190bc', steps: ['button Confirm*'] },
    ],
    also: ['row Blood Artist'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => String(last(answers, 'OrderTriggers')) === '0,1',
  },
  {
    id: 'replacement',
    goal: 'Two of your cards want to change how many counters are added. Apply Hardened Scales first.',
    asks: /first|replace|which|counter|appl/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseReplacement'],
    table: duel({
      hand: ['Forest'],
      battlefield: [
        'Forest*4',
        { card: 'Walking Ballista', counters: [['+1/+1', 2]] },
        'Hardened Scales',
        'Doubling Season',
      ],
    }),
    lead: { until: { kind: 'ChooseReplacement' }, lines: activate('Walking Ballista', 0) },
    steps: ['row Hardened Scales'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'ChooseReplacement') !== undefined,
  },
  {
    id: 'name-card',
    goal: "Cast Sorcerous Spyglass, look at Bo's hand and name Garruk Wildspeaker.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseName'],
    table: duel(
      { hand: ['Sorcerous Spyglass', 'Island'], battlefield: ['Island*3'] },
      { hand: ['Garruk Wildspeaker', 'Craw Wurm', 'Forest'], battlefield: ['Forest*4'] },
    ),
    steps: ['hand Sorcerous Spyglass', 'button Pay for me', 'button Confirm*', 'button Garruk Wildspeaker'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Sorcerous Spyglass', 0).length === 1,
  },
  // Abilities
  {
    id: 'loyalty',
    goal: 'Use Garruk to make a 3/3 Beast.',
    asks: /land|cast|play|main|abilit|equip/i,
    weight: 2,
    kinds: ['Priority', 'ChooseOption'],
    table: duel({
      hand: ['Craw Wurm'],
      battlefield: ['Forest*3', { card: 'Garruk Wildspeaker', counters: [['loyalty', 3]] }],
    }),
    steps: ['card Garruk Wildspeaker @0', 'row Beast', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Beast', 0).length === 1,
  },
  {
    id: 'equip',
    goal: 'Put Bonesplitter on your Centaur Courser.',
    asks: /land|cast|play|main|abilit|equip/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel({
      hand: ['Craw Wurm'],
      battlefield: ['Forest*2', 'Bonesplitter', 'Centaur Courser', 'Llanowar Elves'],
    }),
    steps: [
      'card Bonesplitter @0',
      'card Centaur Courser @0',
      'owed button Pay for me',
      'owed button Confirm*',
      'pass',
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Bonesplitter', 0)[0]?.attached_to === on(view, 'Centaur Courser', 0)[0]?.id,
  },
  // Combat
  {
    id: 'to-combat',
    goal: 'Keep your cards for now. Move on to combat so that you can attack.',
    asks: /land|cast|play|main|next|pass/i,
    weight: 3,
    kinds: ['Priority'],
    table: duel(
      { hand: ['Giant Growth', 'Craw Wurm'], battlefield: ['Forest*3', 'Centaur Courser'] },
      { battlefield: ['Island*3'] },
    ),
    steps: ['pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => view.turn.step === 'DeclareAttackers',
  },
  {
    id: 'attack-all',
    goal: 'Attack Bo with both of your creatures.',
    asks: /attack/i,
    weight: 3,
    kinds: ['DeclareAttackers'],
    table: duel(
      { hand: ['Craw Wurm'], battlefield: ['Forest*3', 'Centaur Courser', 'Grizzly Bears'] },
      { battlefield: ['Island*3'] },
      { at: OWN_COMBAT },
    ),
    steps: ['button Attack with all|Choose all*|All', 'button Confirm*', 'pass'],
    also: ['card Centaur Courser @0', 'card Grizzly Bears @0'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => life(view, 1) === 15,
  },
  {
    id: 'attack-one',
    goal: 'Attack Bo with Centaur Courser only. Keep the others home.',
    asks: /attack/i,
    weight: 3,
    kinds: ['DeclareAttackers'],
    table: duel(
      {
        hand: ['Craw Wurm'],
        battlefield: ['Forest*3', 'Centaur Courser', 'Grizzly Bears', 'Llanowar Elves'],
      },
      { battlefield: ['Island*3'] },
      { at: OWN_COMBAT },
    ),
    steps: ['card Centaur Courser @0', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 1 },
    done: ({ view }) => life(view, 1) === 17,
  },
  {
    id: 'attack-split',
    goal: 'Attack Bo with Centaur Courser and Di with Grizzly Bears.',
    asks: /attack/i,
    weight: 2,
    kinds: ['DeclareAttackers'],
    table: {
      format: 'commander',
      at: OWN_COMBAT,
      seats: [
        { hand: ['Craw Wurm'], battlefield: ['Forest*3', 'Centaur Courser', 'Grizzly Bears'] },
        { battlefield: ['Forest*3'] },
        { battlefield: ['Island*3', 'Silvercoat Lion'] },
        { battlefield: ['Mountain*3'] },
      ],
    },
    steps: [
      'card Centaur Courser @0',
      'player 1',
      'card Grizzly Bears @0',
      'player 3',
      'button Confirm*',
      'pass',
    ],
    also: ['card Grizzly Bears @0'],
    fewest: { clicks: 5, questions: 1 },
    done: ({ view }) => life(view, 1) === 37 && life(view, 3) === 38,
  },
  {
    id: 'attack-none',
    goal: "Don't attack this turn.",
    asks: /attack/i,
    weight: 3,
    kinds: ['DeclareAttackers'],
    table: duel(
      { hand: ['Craw Wurm'], battlefield: ['Forest*3', 'Grizzly Bears'] },
      { battlefield: ['Forest*3', 'Leatherback Baloth'] },
      { at: OWN_COMBAT },
    ),
    steps: ['button No attack|No attacks|None|Attack with nothing'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'DeclareAttackers')?.length === 0,
  },
  {
    id: 'block-one',
    goal: "Block Bo's Hill Giant with your Centaur Courser.",
    asks: /block/i,
    weight: 3,
    kinds: ['DeclareBlockers'],
    table: duel(
      { hand: ['Craw Wurm'], battlefield: ['Forest*3', 'Centaur Courser', 'Llanowar Elves'] },
      { battlefield: ['Mountain*4', 'Hill Giant'] },
      { at: THEIR_ATTACK },
    ),
    across: attacking('Hill Giant'),
    steps: ['card Centaur Courser @0', 'button Confirm*'],
    fewest: { clicks: 2, questions: 1 },
    done: ({ answers }) => last(answers, 'DeclareBlockers')?.length === 1,
  },
  {
    id: 'block-choose',
    goal: "Two creatures attack you. Block Bo's Goblin Piker with your Centaur Courser and let the other through.",
    asks: /block/i,
    weight: 3,
    kinds: ['DeclareBlockers'],
    table: duel(
      { hand: ['Craw Wurm'], battlefield: ['Forest*3', 'Centaur Courser'] },
      { battlefield: ['Mountain*4', 'Fire Elemental', 'Goblin Piker'] },
      { at: THEIR_ATTACK },
    ),
    across: attacking('Fire Elemental', 'Goblin Piker'),
    steps: ['card Centaur Courser @0', 'card Goblin Piker @1', 'button Confirm*', 'pass'],
    fewest: { clicks: 3, questions: 1 },
    done: ({ view }) => life(view, 0) === 15 && gone(view, 'Goblin Piker', 1),
  },
  {
    id: 'block-double',
    goal: "Block Bo's Craw Wurm with both of your creatures.",
    asks: /block/i,
    weight: 2,
    kinds: ['DeclareBlockers'],
    table: duel(
      { hand: ['Forest'], battlefield: ['Forest*3', 'Centaur Courser', 'Grizzly Bears'] },
      { battlefield: ['Forest*6', 'Craw Wurm'] },
      { at: THEIR_ATTACK },
    ),
    across: attacking('Craw Wurm'),
    steps: ['card Centaur Courser @0', 'card Grizzly Bears @0', 'button Confirm*'],
    also: ['card Grizzly Bears @0'],
    fewest: { clicks: 3, questions: 1 },
    done: ({ answers }) => last(answers, 'DeclareBlockers')?.length === 2,
  },
  {
    id: 'block-none',
    goal: "Don't block. Take the damage.",
    asks: /block/i,
    weight: 3,
    kinds: ['DeclareBlockers'],
    table: duel(
      { hand: ['Forest'], battlefield: ['Forest*3', 'Llanowar Elves'] },
      { battlefield: ['Mountain*4', 'Hill Giant'] },
      { at: THEIR_ATTACK },
    ),
    across: attacking('Hill Giant'),
    steps: ['button No blocks|No block', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => life(view, 0) === 17,
  },
  {
    id: 'trample-damage',
    goal: 'Your 6/6 with trample is blocked by a 3/3 and a 2/2. Kill both and give Bo the rest of the damage.',
    asks: /damage|assign/i,
    weight: 1,
    kinds: ['AssignDamage'],
    table: duel(
      { hand: ['Forest'], battlefield: ['Forest*3', 'Rampaging Baloths'] },
      { battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears'] },
      { at: OWN_COMBAT },
    ),
    across: { 1: [blockAll] },
    lead: { until: { kind: 'AssignDamage' }, lines: [attackAll] },
    steps: ['button Confirm*', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => life(view, 1) === 19,
  },
  {
    id: 'combat-trick',
    goal: 'Your Grizzly Bears are blocked by a 3/3. Save them with Giant Growth.',
    asks: /cast|play|pass|respond|block|combat/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Giant Growth', 'Craw Wurm'], battlefield: ['Forest*3', 'Grizzly Bears'] },
      { battlefield: ['Forest*4', 'Centaur Courser'] },
      { at: OWN_COMBAT },
    ),
    across: { 1: [blockAll] },
    lead: { until: { kind: 'Priority', step: 'DeclareBlockers' }, lines: [attackAll] },
    steps: ['hand Giant Growth', 'card Grizzly Bears @0', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Grizzly Bears', 0)[0]?.power === 5,
  },
  // The other player's turn and the pace of the game
  {
    id: 'counter-spell',
    goal: 'Bo casts Hill Giant. Stop it with Counterspell.',
    asks: /respond|hill giant|cast|resolve|counter/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Counterspell', 'Serra Angel'], battlefield: ['Island*3'] },
      { hand: ['Hill Giant'], battlefield: ['Mountain*4'] },
      { at: [6, 1, 'Main1'] },
    ),
    across: { 1: castAt('Hill Giant') },
    steps: ['hand Counterspell', 'pick Hill Giant', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => view.objects.some((one) => one.name === 'Hill Giant' && one.zone.Graveyard === 1),
  },
  {
    id: 'let-resolve',
    goal: "Bo casts Hill Giant. You don't mind. Let it happen.",
    asks: /respond|hill giant|cast|resolve|counter/i,
    weight: 3,
    kinds: ['Priority'],
    table: duel(
      { hand: ['Counterspell', 'Serra Angel'], battlefield: ['Island*3'] },
      { hand: ['Hill Giant'], battlefield: ['Mountain*4'] },
      { at: [6, 1, 'Main1'] },
    ),
    across: { 1: castAt('Hill Giant') },
    steps: ['pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Hill Giant', 1).length === 1,
  },
  {
    id: 'end-turn',
    goal: 'Keep your cards. End your turn.',
    asks: /land|cast|play|main|pass/i,
    weight: 3,
    kinds: ['Priority'],
    table: duel(
      {
        hand: ['Giant Growth', 'Craw Wurm'],
        battlefield: ['Forest*3', { card: 'Centaur Courser', tapped: true }],
      },
      { battlefield: ['Island*3'] },
      { at: [5, 0, 'Main2'] },
    ),
    ways: [
      {
        name: 'End turn in the menu of a phone',
        until: END_TURN_OUT,
        steps: ['button End turn*'],
        touch: ['button More ways to pass', 'menuitem End turn*'],
      },
      { name: 'End turn in the dock', since: END_TURN_OUT, steps: ['button End turn*'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => view.turn.number > 5,
  },
  {
    id: 'discard-hand-size',
    goal: 'End your turn. You have one card too many: throw away a Forest.',
    asks: /land|cast|play|main|pass/i,
    weight: 1,
    kinds: ['Priority', 'Discard'],
    table: duel(
      { hand: ['Craw Wurm*3', 'Forest*2', 'Serra Angel*3'], battlefield: ['Forest*2'] },
      { battlefield: ['Island*3'] },
      { at: [5, 0, 'Main2'] },
    ),
    ways: [
      {
        name: 'End turn in the menu of a phone',
        until: END_TURN_OUT,
        steps: ['button End turn*', 'hand Forest', 'button Confirm*'],
        touch: ['button More ways to pass', 'menuitem End turn*', 'hand Forest', 'button Confirm*'],
      },
      {
        name: 'End turn in the dock',
        since: END_TURN_OUT,
        steps: ['button End turn*', 'hand Forest', 'button Confirm*'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => view.objects.some((one) => one.name === 'Forest' && one.zone.Graveyard === 0),
  },
  // Questions few games ever ask
  {
    id: 'loop',
    goal: 'Your cards repeat themselves for as long as you like. Run them 10 times.',
    asks: /loop|repeat|times/i,
    weight: 1,
    kinds: ['Loop'],
    table: duel({ hand: ['Polyraptor'], battlefield: ['Forest*8', 'Where Ancients Tread'] }),
    lead: { until: { kind: 'Loop' }, lines: [...castAt('Polyraptor'), always, aimAtNewest('Polyraptor')] },
    steps: ['button Repeat 10 times'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'Loop')?.Repeat === 10,
  },
  {
    id: 'reroll-die',
    goal: 'You rolled a die. Keep what you rolled.',
    asks: /roll|die|dice/i,
    weight: 1,
    kinds: ['R706ChooseDice'],
    table: duel({ hand: ['Contact Other Plane'], battlefield: ['Island*6', 'Monitor Monitor'] }),
    lead: { until: { kind: 'R706ChooseDice' }, lines: castAt('Contact Other Plane') },
    steps: ['button Keep the results'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'R706ChooseDice')?.length === 0,
  },
  {
    id: 'block-piles',
    goal: 'Bo hides who attacks. Put Centaur Courser in the first pile and Silvercoat Lion in the second.',
    asks: /pile|block/i,
    weight: 1,
    kinds: ['R509BlockPiles'],
    table: duel(
      { hand: ['Forest'], battlefield: ['Forest*3', 'Centaur Courser', 'Silvercoat Lion'] },
      { hand: ['Camouflage'], battlefield: ['Forest*3', 'Grizzly Bears', 'Craw Wurm'] },
      { at: THEIR_ATTACK },
    ),
    across: { 1: [attackAll, ...castAt('Camouflage')] },
    lead: { until: { kind: 'R509BlockPiles' }, lines: [] },
    steps: ['button Centaur Courser in pile 1', 'button Silvercoat Lion in pile 2', 'button Confirm*'],
    also: ['button Silvercoat Lion in pile 2'],
    fewest: { clicks: 3, questions: 1 },
    done: ({ answers }) => last(answers, 'R509BlockPiles')?.every((pile) => pile.length === 1) === true,
  },
  {
    id: 'sectors',
    goal: 'Your planeswalker splits the battlefield. Put Centaur Courser in the beta sector.',
    asks: /sector|alpha|beta|assign/i,
    weight: 1,
    kinds: ['P170aAssignSectors'],
    table: duel(
      {
        hand: ['Island'],
        battlefield: ['Island*3', 'Centaur Courser', { card: 'Space Beleren', counters: [['loyalty', 3]] }],
      },
      { battlefield: ['Mountain*3', 'Hill Giant'] },
    ),
    lead: { until: { kind: 'P170aAssignSectors' }, lines: [] },
    steps: ['button Centaur Courser in beta', 'button Confirm*'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ answers }) => last(answers, 'P170aAssignSectors')?.[0]?.[1] === 'Beta',
  },
  // Two-Headed Giant
  {
    id: 'team-attack',
    goal: 'Attack the other team with both of your creatures.',
    asks: /attack/i,
    weight: 1,
    kinds: ['DeclareAttackers'],
    table: heads({ battlefield: ['Forest*3', 'Centaur Courser', 'Grizzly Bears'] }, OWN_COMBAT),
    steps: ['button Attack with all|Choose all*|All', 'button Confirm*', 'pass'],
    also: ['card Centaur Courser @0', 'card Grizzly Bears @0'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => life(view, 1) === 25,
  },
  {
    id: 'team-burn',
    goal: 'Deal 3 damage to the other team with Lightning Bolt.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: heads({ hand: ['Lightning Bolt', 'Hill Giant'], battlefield: ['Mountain'] }),
    steps: ['hand Lightning Bolt', 'player 1', 'button Pay for me', 'button Confirm*', 'pass'],
    touch: ['hand Lightning Bolt', 'button Bo*', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => life(view, 1) === 27,
  },
  {
    id: 'team-help',
    goal: "Make your teammate Cy's Grizzly Bears bigger with Giant Growth.",
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: heads({ hand: ['Giant Growth', 'Craw Wurm'], battlefield: ['Forest'] }),
    steps: ['hand Giant Growth', 'card Grizzly Bears @2', 'button Pay for me', 'button Confirm*', 'pass'],
    touch: ['hand Giant Growth', 'pick Grizzly Bears', 'button Pay for me', 'button Confirm*', 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Grizzly Bears', 2)[0]?.power === 5,
  },
  // A free-for-all of six
  {
    id: 'six-attack',
    goal: 'Attack Eli, the fifth player of six, with Craw Wurm.',
    asks: /attack/i,
    weight: 1,
    kinds: ['DeclareAttackers'],
    table: six({ battlefield: ['Forest*3', 'Craw Wurm'] }, OWN_COMBAT),
    steps: ['card Craw Wurm @0', 'player 4', 'button Confirm*', 'pass'],
    fewest: { clicks: 3, questions: 1 },
    done: ({ view }) => life(view, 4) === 14,
  },
  {
    id: 'six-burn',
    goal: 'Deal 3 damage to Fay, the last of six players, with Lightning Bolt.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: six({ hand: ['Lightning Bolt', 'Hill Giant'], battlefield: ['Mountain'] }),
    steps: ['hand Lightning Bolt', 'player 5'],
    touch: ['hand Lightning Bolt', 'button Fay*'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => life(view, 5) === 17,
  },
  // The talk at the table
  {
    id: 'chat-say',
    goal: 'Tell the table: good game.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority'],
    table: four({ hand: ['Forest'], battlefield: ['Forest*2'] }),
    steps: ['tab Chat', 'field Message to the table = good game', 'button Send'],
    touch: [
      'button Commands, log, chat and stack*',
      'tab Chat',
      'field Message to the table = good game',
      'button Send',
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) =>
      (await page.getByRole('log', { name: 'Chat' }).getByText('good game').count()) > 0,
  },
  {
    id: 'chat-react',
    goal: 'Show the table that you are amazed.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority'],
    table: four({ hand: ['Forest'], battlefield: ['Forest*2'] }),
    ways: [
      {
        name: 'a line of chat',
        until: ONE_PRESS_REACTS,
        steps: ['tab Chat', 'field Message to the table = Wow', 'button Send'],
        touch: [
          'button Commands, log, chat and stack*',
          'tab Chat',
          'field Message to the table = Wow',
          'button Send',
        ],
      },
      { name: 'the smiley in the top bar', since: ONE_PRESS_REACTS, steps: ['button React', 'button Wow'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.getByText(/: ?Wow$/).count()) > 0,
  },
  // A table watched without a seat
  {
    id: 'feedback-table',
    goal: 'You looked for a button that takes a tapped land back and found none. Tell the people who make this, in a few words.',
    asks: /cast|play|turn|spell|land/i,
    weight: 1,
    kinds: ['Priority'],
    account: {},
    table: duel({ hand: ['Forest', 'Grizzly Bears'], battlefield: ['Forest*2'] }, { hand: ['Forest'] }),
    ways: [
      {
        name: 'the window',
        since: FEEDBACK,
        steps: [
          'button Table menu',
          'button Feedback',
          'button Hard to use',
          'field What did you want to do? = undo a tapped land',
          'button Send',
        ],
      },
    ],
    fewest: { clicks: 3, questions: 2 },
    // The question at the table is still there, unanswered.
    done: async ({ page, view }) =>
      view.turn.step === 'Main1' &&
      on(view, 'Forest', 0).length === 2 &&
      (await page.getByText('Sent. Thank you.').isVisible()),
  },
  {
    id: 'watch-graveyard',
    goal: "You are watching. Look through the cards in Bo's graveyard.",
    asks: /watch|spectat|game|turn/i,
    weight: 1,
    kinds: ['Priority'],
    watch: true,
    account: {},
    table: WATCHED,
    lead: { until: { kind: 'Priority' } },
    steps: ['button Graveyard* @1'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.getByRole('dialog').getByText('Doom Blade').count()) > 0,
  },
  {
    id: 'watch-side',
    goal: "You are watching. Look at the cards in Bo's hand.",
    asks: /watch|spectat|game|turn|side/i,
    weight: 2,
    kinds: ['Priority'],
    watch: true,
    account: {},
    table: WATCHED,
    lead: { until: { kind: 'Priority' } },
    ways: [{ name: 'the side in the bar', since: SIDES, steps: ["button Watch from Bo's side"] }],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.getByText("You see Bo's hand.").count()) > 0,
  },
  {
    id: 'watch-across',
    goal: 'You are watching Bo’s side. Look at the cards in the hand of the player across.',
    asks: /watch|spectat|game|turn|side/i,
    weight: 2,
    kinds: ['Priority'],
    watch: true,
    account: {},
    table: WATCHED,
    lead: { until: { kind: 'Priority' } },
    before: ["button Watch from Bo's side"],
    steps: ["button Watch from You's side"],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.getByText("You see You's hand.").count()) > 0,
  },
  {
    id: 'watch-log',
    goal: 'You are watching. Open the log to read what happened so far.',
    asks: /watch|spectat|game|turn/i,
    weight: 1,
    kinds: ['Priority'],
    watch: true,
    account: {},
    table: WATCHED,
    lead: { until: { kind: 'Priority' } },
    ways: [
      {
        name: 'the area named for a seat',
        until: 'e5eb72b6d5',
        steps: ['tab Log'],
        touch: ['button Commands, log, chat and stack*', 'tab Log'],
      },
      {
        name: 'the area named for a watcher',
        since: 'e5eb72b6d5',
        steps: ['tab Log'],
        touch: ['button Log, chat and stack*', 'tab Log'],
      },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.getByRole('log').filter({ visible: true }).count()) > 0,
  },
]

/** The commit from which a payment opens laid out, so nothing is pressed to have the game propose one. */
const LAID_OUT = '6418f6236'
const PROPOSE = 'button Pay for me'

/** The flow without the press that asks for a payment, for the versions that lay it out themselves. */
function withPaymentLaidOut(flow) {
  if (flow.steps?.includes(PROPOSE) !== true) return flow
  const { steps, touch, ...rest } = flow
  const spared = (lines) => lines?.filter((line) => line !== PROPOSE)
  return {
    ...rest,
    ways: [
      { name: 'the payment asked for', until: LAID_OUT, steps, touch },
      { name: 'the payment laid out', since: LAID_OUT, steps: spared(steps), touch: spared(touch) },
    ],
  }
}

/** The commit from which an arrow key lands on your cards while nothing has the keyboard. */
const ARROWS = '3a4672626'

/**
 * The flows also played by keyboard alone: every target is walked to (`walk` in lib/play.mjs), `key` presses one key.
 * Without steps of its own a flow keeps the ones of the mouse.
 */
const BY_KEYS = {
  'keep-hand': undefined,
  'play-land': undefined,
  'cast-creature': undefined,
  removal: undefined,
  'burn-player': ['hand Lightning Bolt', 'button Bo', 'button Confirm*', 'pass'],
  'modal-spell': ['hand Boros Charm', 'row 4 damage', 'button Bo', 'button Confirm*', 'pass'],
  'to-combat': undefined,
  'attack-all': undefined,
  'attack-one': undefined,
  'block-one': undefined,
  'end-turn': ['key Enter'],
  'discard-hand-size': ['key Enter', 'hand Forest', 'button Confirm*'],
}

/** The commit from which the opening hand has a key for each answer. */
const OPENING_KEYS = '12acfa601'
/** The commit from which a question lets go of the card that asked it: Enter answers and an arrow lands on a target. */
const LETS_GO = '12acfa601'

/** The commit from which the opponents stand before the player themself: Bo is the first of two players. */
const FOE_FIRST = '12acfa601'

/** The commit from which the cards of a discard have number keys. */
const HAND_KEYS = '0622295d4'
/** The commit from which Space on a card that is chosen gives the answer. */
const SPACE_ANSWERS = '0622295d4'

/** Shorter ways by keyboard, with the commit that opened them; without one the number keys were there before. */
const SHORT = {
  'attack-one': [
    {
      name: 'Space on the chosen card',
      since: SPACE_ANSWERS,
      steps: ['card Centaur Courser @0', 'key Space', 'css [data-slot="primary-action"]'],
    },
  ],
  'block-one': [
    {
      name: 'Space on the chosen card',
      since: SPACE_ANSWERS,
      steps: ['card Centaur Courser @0', 'key Space'],
    },
  ],
  'discard-hand-size': [{ since: HAND_KEYS, steps: ['key Enter', 'key 4', 'key Enter'] }],
  'keep-hand': [{ since: OPENING_KEYS, steps: ['key k'] }],
  'cast-creature': [{ since: LETS_GO, steps: ['hand Grizzly Bears', 'key Enter', 'pass'] }],
  removal: [{ since: LETS_GO, steps: ['hand Doom Blade', 'card Centaur Courser @1', 'key Enter', 'pass'] }],
  'burn-player': [
    { since: LETS_GO, until: FOE_FIRST, steps: ['hand Lightning Bolt', 'key 2', 'key Enter', 'pass'] },
    { since: FOE_FIRST, steps: ['hand Lightning Bolt', 'key 1', 'key Enter', 'pass'] },
  ],
  'modal-spell': [
    { steps: ['hand Boros Charm', 'key 1', 'button Bo', 'button Confirm*', 'pass'] },
    { since: LETS_GO, until: FOE_FIRST, steps: ['hand Boros Charm', 'key 1', 'key 2', 'key Enter', 'pass'] },
    { since: FOE_FIRST, steps: ['hand Boros Charm', 'key 1', 'key 1', 'key Enter', 'pass'] },
  ],
}

/** `flow` for a player whose hands never leave the keyboard. */
function byKeys(flow) {
  const { steps, touch: _, ways, ...rest } = flow
  const path = BY_KEYS[flow.id] ?? steps ?? ways.at(-1).steps
  return {
    ...rest,
    id: `${flow.id}-keys`,
    goal: `${flow.goal} Use only the keyboard.`,
    weight: 1,
    keyboard: true,
    ways: [
      { name: 'Tab from place to place', until: ARROWS, steps: path },
      { name: 'an arrow to the cards', since: ARROWS, arrows: true, steps: path },
      ...(SHORT[flow.id] ?? []).map((way) => ({ name: 'the keys of the answers', arrows: true, ...way })),
    ],
  }
}

const PLAYED = FLOWS.map(withPaymentLaidOut)

export const TABLE = [
  ...PLAYED,
  ...PLAYED.filter((flow) => flow.id in BY_KEYS).map(byKeys),
  ...ABILITIES,
  ...ASKS,
  ...ONCE,
  ...MANA,
  ...OPTIONS,
  ...READING,
  ...SIGHT,
  ...LATE,
].map(paidAtOnce)
