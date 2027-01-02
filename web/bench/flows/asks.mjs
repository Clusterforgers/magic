/**
 * Plays whose questions belong together or whose card lies outside the hand (docs/ui-abilities.md). Shaped as the flows of
 * `table.mjs`.
 */
import { castAt } from '../lib/table.mjs'
import { ALL_SHOWN } from './options.mjs'
import { bo, duel, four, gone, last, life, on, tapped } from './told.mjs'

/** How much to pay is asked with whether to pay. */
const AMOUNT_ASKED = 'ac4b1da1d'
/** An X that counts targets is asked as its targets. */
const X_COUNTED = 'ac4b1da1d'
/** Cards to use from the graveyard and exile stand beside the hand. */
export const BESIDE_HAND = 'ac4b1da1d'
/** The last share of a cast answers, the rest goes where it destroys. */
export const SHARES_ANSWER = 'ac4b1da1d'

/** A graveyard's list says how far it is for the cards that count it. */
const GOALS_SAID = '5c2b74949'

/** The button of a choice says what no pick means. */
const NONE_SAID = '567c31f231'
/** The button of a target question left open says what it does, "Choose none". */
const NONE_CHOSEN = '1149745f8'
/** The first numbers of a wide range are buttons from here on. */
const X_BY_BUTTON = '49daa9e0a'

const PAY = 'owed button Confirm payment'
const CAST = /land|cast|play|main/i
const rich = {
  hand: ['Forest*3'],
  battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears', 'Sol Ring', 'Smothering Tithe'],
}
const inYard = (view, name) => view.objects.some((one) => one.name === name && one.zone?.Graveyard === 0)

export const ASKS = [
  {
    id: 'pay-any-amount',
    goal: 'Cast Minds Aglow and pay 3 mana for it as it resolves, so that each player draws three cards.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'YesNo', 'ChooseNumber'],
    table: duel({ hand: ['Minds Aglow'], battlefield: ['Island*4'] }),
    ways: [
      {
        name: 'yes, then the number',
        until: AMOUNT_ASKED,
        steps: [
          'hand Minds Aglow',
          PAY,
          'css [data-answer=yes]',
          'field Choose a value for X. = 3',
          'css [data-slot=number-confirm]',
          PAY,
        ],
      },
      {
        name: 'the number at once',
        since: AMOUNT_ASKED,
        steps: [
          'hand Minds Aglow',
          PAY,
          'field How much mana do you pay? = 3',
          'css [data-slot=number-confirm]',
          PAY,
        ],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => on(view, 'Island', 0).every(tapped),
  },
  {
    id: 'one-from-each-graveyard',
    goal: 'Cast Sepulchral Primordial and put Serra Angel, Craw Wurm and Hill Giant from the other graveyards onto the battlefield under your control.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseTargets', 'YesNo'],
    table: {
      seats: [
        { hand: ['Sepulchral Primordial'], battlefield: ['Swamp*7'] },
        { hand: ['Forest'], battlefield: ['Forest*2'], graveyard: ['Serra Angel', 'Grizzly Bears'] },
        { hand: ['Forest'], battlefield: ['Forest*2'], graveyard: ['Craw Wurm'] },
        { hand: ['Forest'], battlefield: ['Forest*2'], graveyard: ['Hill Giant', 'Llanowar Elves'] },
      ],
    },
    steps: [
      'hand Sepulchral Primordial',
      PAY,
      'pick Serra Angel',
      'pick Craw Wurm',
      'pick Hill Giant',
      'button Confirm targets*',
      'pick Serra Angel',
      'pick Craw Wurm',
      'pick Hill Giant',
      'button Confirm: *|Confirm*',
      'pass',
    ],
    fewest: { clicks: 5, questions: 3 },
    done: ({ view }) =>
      ['Serra Angel', 'Craw Wurm', 'Hill Giant'].every((name) => on(view, name, 0).length === 1),
  },
  {
    id: 'escalate',
    goal: "Cast Collective Resistance and destroy both Bo's Sol Ring and Smothering Tithe.",
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Collective Resistance'], battlefield: ['Forest*5', 'Grizzly Bears'] }, rich),
    steps: [
      'hand Collective Resistance',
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
    id: 'x-of-targets',
    goal: "Exile Bo's Centaur Courser and Grizzly Bears with Curse of the Swine.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseNumber', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Curse of the Swine'], battlefield: ['Island*6'] }, rich),
    ways: [
      {
        name: 'X, then its targets',
        until: X_COUNTED,
        steps: [
          'hand Curse of the Swine',
          'button 2, total*',
          'card Centaur Courser @1',
          'card Grizzly Bears @1',
          PAY,
          'pass',
        ],
      },
      {
        name: 'the targets say X',
        since: X_COUNTED,
        steps: [
          'hand Curse of the Swine',
          'card Centaur Courser @1',
          'card Grizzly Bears @1',
          'button Confirm X*',
          PAY,
          'pass',
        ],
      },
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1) && gone(view, 'Grizzly Bears', 1),
  },
  {
    id: 'graveyard-ability',
    goal: 'Unearth Cityscape Leveler from your graveyard.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Island'],
      battlefield: ['Island*8'],
      graveyard: ['Opt', 'Cityscape Leveler', 'Hill Giant'],
    }),
    ways: [
      {
        until: BESIDE_HAND,
        steps: ['css button[data-zone=graveyard]:not([disabled])', 'card Cityscape Leveler', PAY, 'pass'],
      },
      { since: BESIDE_HAND, steps: ['hand Cityscape Leveler', PAY, 'pass'] },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Cityscape Leveler', 0).length === 1,
  },
  {
    id: 'graveyard-full-hand',
    goal: 'Your hand is full. Unearth Cityscape Leveler from your graveyard.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Hill Giant*7'],
      battlefield: ['Island*8'],
      graveyard: ['Opt', 'Cityscape Leveler', 'Hill Giant'],
    }),
    steps: [
      'css :is([data-slot="hand-beside"] button, [data-slot="pile-use"], [data-pile-card])[aria-label^="Cityscape Leveler"]',
      PAY,
      'pass',
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Cityscape Leveler', 0).length === 1,
  },
  {
    id: 'graveyard-goals',
    goal: 'Patchwork Beastie may attack once your graveyard has enough card types. Find out how many it asks for and how many there are.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority'],
    table: duel({
      hand: ['Forest', 'Craw Wurm'],
      battlefield: ['Forest*3', 'Patchwork Beastie'],
      graveyard: ['Opt', 'Hill Giant', 'Faithless Looting'],
    }),
    ways: [
      {
        name: 'the card says how many it asks for, the list how many there are',
        until: GOALS_SAID,
        steps: ['card Patchwork Beastie', 'button Graveyard* @0'],
        // On a phone the card covers the board and its pods.
        touch: ['card Patchwork Beastie', 'button Close*', 'button Graveyard* @0'],
      },
      { name: 'the list says both', since: GOALS_SAID, steps: ['button Graveyard* @0'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) =>
      (await page
        .locator('[role="dialog"]')
        .filter({ hasText: /3 (of 4 )?card types/, visible: true })
        .count()) > 0,
  },
  {
    id: 'quick-targets',
    goal: 'Cast Coordinated Assault on both of your own creatures.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel({
      hand: ['Coordinated Assault'],
      battlefield: ['Mountain*2', 'Hill Giant', 'Grizzly Bears'],
    }),
    steps: ['hand Coordinated Assault', 'button Select all owned', 'button Confirm targets*', PAY, 'pass'],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) =>
      on(view, 'Hill Giant', 0)[0]?.power === 4 && on(view, 'Grizzly Bears', 0)[0]?.power === 3,
  },
  {
    id: 'graveyard-cast',
    goal: 'Cast Dawn, the other half of Dusk // Dawn, from your graveyard to return Grizzly Bears to your hand.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Island'],
      battlefield: ['Plains*5'],
      graveyard: ['Grizzly Bears', 'Dusk // Dawn'],
    }),
    ways: [
      {
        until: BESIDE_HAND,
        steps: ['css button[data-zone=graveyard]:not([disabled])', 'card Dusk', PAY, 'pass'],
      },
      { since: BESIDE_HAND, steps: ['hand Dusk', PAY, 'pass'] },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => !inYard(view, 'Grizzly Bears') && !inYard(view, 'Dusk // Dawn'),
  },
  {
    id: 'exile-cast',
    goal: "Cast Swift End, the adventure of Murderous Rider, on Bo's Centaur Courser, then cast the Rider from exile.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseOption', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Murderous Rider // Swift End'], battlefield: ['Swamp*6'] },
      { hand: ['Forest'], battlefield: ['Forest*2', 'Centaur Courser', 'Grizzly Bears'] },
    ),
    ways: [
      {
        until: BESIDE_HAND,
        steps: [
          'hand Murderous Rider',
          'button Swift End*',
          'card Centaur Courser @1',
          PAY,
          'css button[data-zone=exile]:not([disabled])',
          'card Murderous Rider',
          PAY,
          'pass',
        ],
      },
      {
        since: BESIDE_HAND,
        steps: [
          'hand Murderous Rider',
          'button Swift End*',
          'card Centaur Courser @1',
          PAY,

          'hand Murderous Rider',
          PAY,
          'pass',
        ],
      },
    ],
    fewest: { clicks: 5, questions: 5 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1) && on(view, 'Murderous Rider', 0).length === 1,
  },
  {
    id: 'equal-triggers',
    goal: 'Cast Ravenous Chupacabra. Each of its two triggers destroys a creature: Centaur Courser and Grizzly Bears.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'OrderTriggers'],
    table: duel(
      { hand: ['Ravenous Chupacabra'], battlefield: ['Swamp*4', 'Panharmonicon', 'Impact Tremors'] },
      rich,
    ),
    steps: [
      'hand Ravenous Chupacabra',
      PAY,
      'button Confirm order',
      'card Centaur Courser @1',
      'card Grizzly Bears @1',
      'pass',
    ],
    fewest: { clicks: 4, questions: 4 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1) && gone(view, 'Grizzly Bears', 1),
  },
  {
    id: 'divided-by-a-trigger',
    goal: 'Cast Fury and have it deal 3 damage to Centaur Courser and 1 damage to Llanowar Elves.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseOption', 'PayMana', 'ChooseTargets'],
    table: duel(
      { hand: ['Fury'], battlefield: ['Mountain*5'] },
      { ...bo, battlefield: ['Forest*4', 'Centaur Courser', 'Llanowar Elves'] },
    ),
    ways: [
      {
        steps: [
          'hand Fury',
          PAY,
          'card Llanowar Elves @1',
          'card Centaur Courser @1',
          'card Centaur Courser @1',
          'card Centaur Courser @1',
          'button Confirm targets*',
          'pass',
        ],
      },
      {
        since: SHARES_ANSWER,
        until: ALL_SHOWN,
        steps: [
          'hand Fury',
          PAY,
          'card Llanowar Elves @1',
          'card Centaur Courser @1',
          'css [data-slot=give-rest]',
          'button Confirm targets*',
          'pass',
        ],
      },
      {
        since: ALL_SHOWN,
        steps: [
          'hand Fury',
          'css [data-slot=option-list] button',
          PAY,
          'card Llanowar Elves @1',
          'card Centaur Courser @1',
          'css [data-slot=give-rest]',
          'button Confirm targets*',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 5, questions: 3 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1) && gone(view, 'Llanowar Elves', 1),
  },
  {
    id: 'divided-by-a-spell',
    goal: 'Cast Fire, one half of Fire // Ice, and deal 1 damage to Llanowar Elves and 1 damage to Bo.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseOption', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Fire // Ice'], battlefield: ['Mountain*2', 'Island'] },
      { ...bo, battlefield: ['Forest*4', 'Centaur Courser', 'Llanowar Elves'] },
    ),
    ways: [
      {
        until: SHARES_ANSWER,
        steps: [
          'hand Fire',
          'css button[aria-keyshortcuts="1"]',
          'card Llanowar Elves @1',
          'player 1',
          'button Confirm targets*',
          PAY,
          'pass',
        ],
      },
      {
        since: SHARES_ANSWER,
        steps: [
          'hand Fire',
          'css button[aria-keyshortcuts="1"]',
          'card Llanowar Elves @1',
          'player 1',
          PAY,
          'pass',
        ],
      },
    ],
    fewest: { clicks: 5, questions: 4 },
    done: ({ view }) => gone(view, 'Llanowar Elves', 1) && life(view, 1) === 19,
  },
  {
    id: 'ninjutsu-early',
    goal: 'Use Ninja of the Deep Hours by its ninjutsu this turn: attack with Llanowar Elves and swap the Ninja in.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'DeclareAttackers', 'ChooseCards', 'PayMana'],
    table: duel(
      { hand: ['Ninja of the Deep Hours'], battlefield: ['Island*2', 'Llanowar Elves'] },
      { hand: ['Forest'], battlefield: ['Forest*2'] },
    ),
    steps: ['hand Ninja of the Deep Hours'],
    fewest: { clicks: 1, questions: 1 },
    done: () => true,
  },
  {
    id: 'spree-copy',
    goal: 'Bo casts Lightning Bolt at your Serra Angel. Copy it with Return the Favor and aim the copy at Bo.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Return the Favor', 'Opt'], battlefield: ['Mountain*4', 'Serra Angel'] },
      { ...bo, hand: ['Lightning Bolt'], battlefield: ['Mountain*2', 'Centaur Courser'] },
      { at: [6, 1, 'Main1'] },
    ),
    across: { 1: castAt('Lightning Bolt', 'Serra Angel') },
    steps: [
      'hand Return the Favor',
      'button Copy target*',
      'button Confirm modes',
      'css [data-candidate]',
      PAY,
      'player 1',
      'pass',
    ],
    fewest: { clicks: 5, questions: 5 },
    done: ({ view }) => life(view, 1) === 17,
  },
  {
    id: 'no-target',
    goal: 'Cast Tandem Tactics for its 2 life alone: let no creature have the bonus.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Tandem Tactics', 'Opt'], battlefield: ['Plains*2', 'Grizzly Bears'] }, rich),
    ways: [
      {
        name: 'Confirm with nothing chosen',
        until: NONE_SAID,
        steps: ['hand Tandem Tactics', 'button Confirm targets*', 'pass'],
      },
      {
        name: 'the button says no targets',
        since: NONE_SAID,
        until: NONE_CHOSEN,
        steps: ['hand Tandem Tactics', 'button No targets', 'pass'],
      },
      {
        name: 'the button chooses none',
        since: NONE_CHOSEN,
        steps: ['hand Tandem Tactics', 'button Choose none', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) => life(view, 0) === 22,
  },
  {
    id: 'find-nothing',
    goal: 'Cast Rampant Growth, look through your library and leave every land in it.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Rampant Growth', 'Opt'],
      battlefield: ['Forest*2'],
      library: ['Forest*4', 'Grizzly Bears*3', 'Swamp*2'],
    }),
    ways: [
      {
        name: 'Confirm with nothing chosen',
        until: NONE_SAID,
        steps: ['hand Rampant Growth', 'button Confirm*|None'],
      },
      {
        name: 'the button says find nothing',
        since: NONE_SAID,
        steps: ['hand Rampant Growth', 'button Find nothing'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => inYard(view, 'Rampant Growth'),
  },
  {
    id: 'names-the-player',
    goal: 'Bo casts Grizzly Bears. Let your Suture Priest cost them 1 life for it.',
    asks: /life|lose/i,
    weight: 1,
    kinds: ['Priority', 'YesNo'],
    table: duel(
      { hand: ['Forest'], battlefield: ['Plains*2', 'Suture Priest'] },
      { ...bo, hand: ['Grizzly Bears'], battlefield: ['Forest*2'] },
      { at: [6, 1, 'Main1'] },
    ),
    across: { 1: castAt('Grizzly Bears') },
    lead: { until: { kind: 'YesNo' }, lines: [] },
    steps: ['css [data-answer=yes]'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => life(view, 1) === 19,
  },
  {
    id: 'x-paid-in-life',
    goal: 'Cast Toxic Deluge so that every creature gets -3/-3.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseNumber', 'PayMana'],
    table: duel({ hand: ['Toxic Deluge', 'Opt'], battlefield: ['Swamp*3', 'Craw Wurm'] }, rich),
    ways: [
      {
        name: 'counted up in the field',
        until: X_BY_BUTTON,
        steps: [
          'hand Toxic Deluge',
          'button More',
          'button More',
          'button More',
          'button X = 3',
          PAY,
          'pass',
        ],
      },
      {
        name: 'a button for each number',
        since: X_BY_BUTTON,
        steps: ['hand Toxic Deluge', 'button 3|3, total cost*', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) =>
      life(view, 0) === 17 && gone(view, 'Centaur Courser') && on(view, 'Craw Wurm').length === 1,
  },
  {
    id: 'crew-by-power',
    goal: 'Crew Shorikai, Genesis Engine with your Serra Angel, Craw Wurm and Grizzly Bears.',
    asks: /land|cast|play|main|use/i,
    weight: 2,
    kinds: ['Priority', 'ChooseCards'],
    table: duel(
      {
        hand: ['Opt'],
        battlefield: [
          'Island*2',
          'Shorikai, Genesis Engine',
          'Serra Angel',
          'Craw Wurm',
          'Grizzly Bears',
          'Llanowar Elves',
        ],
      },
      rich,
    ),
    steps: [
      'card Shorikai, Genesis Engine',
      'css [data-slot=ability-chooser] [role=menuitem] >> nth=1',
      'card Serra Angel',
      'card Craw Wurm',
      'card Grizzly Bears @0',
      'button Confirm*',
      'pass',
    ],
    fewest: { clicks: 5, questions: 2 },
    done: ({ view }) =>
      ['Serra Angel', 'Craw Wurm', 'Grizzly Bears'].every((name) => on(view, name, 0).every(tapped)),
  },
  {
    id: 'vote-for-a-word',
    goal: 'Cast Capital Punishment and vote so that each opponent discards cards.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseOption'],
    table: four({ hand: ['Capital Punishment'], battlefield: ['Swamp*6'] }, rich),
    steps: ['hand Capital Punishment', PAY, 'button Taxes*|taxes*'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ answers }) => last(answers, 'ChooseOption') !== undefined,
  },
  {
    id: 'keep-within-power',
    goal: 'Cast Slaughter the Strong and keep your Grizzly Bears and Llanowar Elves.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel(
      {
        hand: ['Slaughter the Strong', 'Opt'],
        battlefield: ['Plains*3', 'Serra Angel', 'Grizzly Bears', 'Llanowar Elves'],
      },
      { hand: ['Forest'], battlefield: ['Forest*2'] },
    ),
    steps: [
      'hand Slaughter the Strong',
      PAY,
      'card Grizzly Bears',
      'card Llanowar Elves',
      'button Confirm*',
      'pass',
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => gone(view, 'Serra Angel') && on(view, 'Grizzly Bears', 0).length === 1,
  },
]
