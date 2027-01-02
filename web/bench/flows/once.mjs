/** Plays whose questions hang together and are asked as one (docs/ui-abilities.md). Shaped as the flows of `table.mjs`. */
import { bo, duel, gone, life, on, tapped } from './told.mjs'

/** The commit from which the cards a cost needs are asked with their number, and targets of several kinds together. */
export const TOGETHER = '237876d8f'

/** The commit from which the cards a yes leads to are asked with it. */
export const CHOSEN_IS_YES = '237876d8f'

/** The commit from which a mode, a way to cast and an optional cost are asked with the targets they lead to. */
export const WITH_TARGETS = 'UK5B_COMMIT'

const PAY = 'owed button Confirm payment'
const CAST = /land|cast|play|main/i
const KINDS = ['Priority', 'ChooseTargets', 'PayMana']
const BO =
  'css [data-slot="player-targets"] button:has-text("Bo"), [data-slot="player-answers"] button:has-text("Bo")'
const MODES = 'css [data-slot="mode-list"] button >> nth=0'
const WAY = 'css [data-slot="option-list"] button >> nth=0'
const KICKED = 'css [data-cost="0"]'
const TAPS = ['Grizzly Bears', 'Silvercoat Lion', 'Hill Giant'].map((name) => `card ${name} @0`)

export const ONCE = [
  {
    id: 'two-kinds-of-target',
    goal: "Destroy Bo's Hill Giant and Forest with Plague Spores.",
    asks: CAST,
    weight: 2,
    kinds: KINDS,
    table: duel(
      { hand: ['Plague Spores', 'Swamp'], battlefield: ['Swamp*4', 'Mountain*2', 'Silvercoat Lion'] },
      { ...bo, battlefield: ['Island*3', 'Forest', 'Hill Giant', 'Centaur Courser'] },
    ),
    steps: ['hand Plague Spores', 'card Hill Giant @1', 'card Forest @1', PAY, 'pass'],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => gone(view, 'Hill Giant', 1) && gone(view, 'Forest', 1),
  },
  {
    id: 'another-target',
    goal: "Cast Consume Strength: your Silvercoat Lion gets +2/+2 and Bo's Grizzly Bears gets -2/-2.",
    asks: CAST,
    weight: 2,
    kinds: KINDS,
    table: duel(
      { hand: ['Consume Strength', 'Swamp'], battlefield: ['Swamp*2', 'Forest*2', 'Silvercoat Lion'] },
      { ...bo, battlefield: ['Forest*3', 'Grizzly Bears', 'Hill Giant'] },
    ),
    steps: ['hand Consume Strength', 'card Silvercoat Lion @0', 'card Grizzly Bears @1', PAY, 'pass'],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) =>
      gone(view, 'Grizzly Bears', 1) && on(view, 'Silvercoat Lion', 0).some((one) => one.power === 4),
  },
  {
    id: 'four-kinds-of-target',
    goal: "Destroy Bo's Sol Ring, Hill Giant, Smothering Tithe and Island with Decimate.",
    asks: CAST,
    weight: 1,
    kinds: KINDS,
    table: duel(
      { hand: ['Decimate', 'Forest'], battlefield: ['Mountain*2', 'Forest*2', 'Silvercoat Lion'] },
      { ...bo, battlefield: ['Plains*3', 'Island', 'Hill Giant', 'Sol Ring', 'Smothering Tithe'] },
    ),
    steps: [
      'hand Decimate',
      'card Sol Ring @1',
      'card Hill Giant @1',
      'card Smothering Tithe @1',
      'card Island @1',
      PAY,
      'pass',
    ],
    fewest: { clicks: 6, questions: 2 },
    done: ({ view }) =>
      ['Sol Ring', 'Hill Giant', 'Smothering Tithe', 'Island'].every((name) => gone(view, name, 1)),
  },
  {
    id: 'cost-needs-cards',
    goal: 'Deal 10 damage to Bo with Explosive Singularity, tapping Grizzly Bears, Silvercoat Lion and Hill Giant for it.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseNumber', 'ChooseCards', 'ChooseTargets', 'PayMana'],
    table: duel(
      {
        hand: ['Explosive Singularity'],
        battlefield: ['Mountain*7', 'Grizzly Bears', 'Silvercoat Lion', 'Hill Giant', 'Centaur Courser'],
      },
      bo,
    ),
    ways: [
      {
        name: 'how often, then a creature each time',
        until: TOGETHER,
        steps: ['hand Explosive Singularity', 'button 3*', ...TAPS, BO, PAY, 'pass'],
      },
      {
        name: 'the creatures',
        since: TOGETHER,
        steps: ['hand Explosive Singularity', ...TAPS, 'button Confirm', BO, PAY, 'pass'],
      },
    ],
    fewest: { clicks: 6, questions: 3 },
    done: ({ view }) => life(view, 1) === 10 && on(view, 'Hill Giant', 0).some(tapped),
  },
  {
    id: 'may-with-its-card',
    goal: 'Cast Faerie Impostor and return Silvercoat Lion to your hand for it.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'YesNo', 'ChooseCards', 'PayMana'],
    table: duel(
      { hand: ['Faerie Impostor'], battlefield: ['Island*3', 'Silvercoat Lion', 'Hill Giant'] },
      bo,
    ),
    ways: [
      {
        name: 'yes, then the card',
        until: CHOSEN_IS_YES,
        steps: ['hand Faerie Impostor', PAY, 'css [data-answer="yes"]', 'card Silvercoat Lion @0'],
      },
      {
        name: 'the card',
        since: CHOSEN_IS_YES,
        steps: ['hand Faerie Impostor', PAY, 'card Silvercoat Lion @0'],
      },
    ],
    fewest: { clicks: 2, questions: 1 },
    done: ({ view }) => gone(view, 'Silvercoat Lion', 0) && on(view, 'Faerie Impostor', 0).length === 1,
  },
  {
    id: 'mode-with-its-target',
    goal: "Deal 3 damage to Bo's Hill Giant with Rip Apart.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Rip Apart'], battlefield: ['Plains*2', 'Mountain*2', 'Silvercoat Lion'] },
      { ...bo, battlefield: ['Forest*3', 'Hill Giant', 'Sol Ring'] },
    ),
    ways: [
      {
        name: 'the mode, then its target',
        until: WITH_TARGETS,
        steps: ['hand Rip Apart', MODES, 'card Hill Giant @1', PAY, 'pass'],
      },
      {
        name: 'the target',
        since: WITH_TARGETS,
        steps: ['hand Rip Apart', 'card Hill Giant @1', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) => gone(view, 'Hill Giant', 1) && on(view, 'Sol Ring', 1).length === 1,
  },
  {
    id: 'way-with-its-target',
    goal: "Return Bo's Hill Giant alone to its owner's hand with Cyclonic Rift.",
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseOption', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Cyclonic Rift'], battlefield: ['Island*7', 'Silvercoat Lion'] },
      { ...bo, battlefield: ['Forest*3', 'Hill Giant', 'Grizzly Bears'] },
    ),
    ways: [
      {
        name: 'the way, then its target',
        until: WITH_TARGETS,
        steps: ['hand Cyclonic Rift', WAY, 'card Hill Giant @1', PAY, 'pass'],
      },
      {
        name: 'the target',
        since: WITH_TARGETS,
        steps: ['hand Cyclonic Rift', 'card Hill Giant @1', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) => gone(view, 'Hill Giant', 1) && on(view, 'Grizzly Bears', 1).length === 1,
  },
  {
    id: 'kicker-with-its-target',
    goal: "Deal 4 damage to Bo's Serra Angel with Burst Lightning, paying its kicker.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseCosts', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Burst Lightning'], battlefield: ['Mountain*6', 'Silvercoat Lion'] },
      { ...bo, battlefield: ['Plains*3', 'Serra Angel', 'Grizzly Bears'] },
    ),
    ways: [
      {
        name: 'the kicker, then the target',
        until: WITH_TARGETS,
        steps: ['hand Burst Lightning', KICKED, 'card Serra Angel @1', PAY, 'pass'],
      },
      {
        name: 'the target, then the kicker',
        since: WITH_TARGETS,
        steps: ['hand Burst Lightning', 'card Serra Angel @1', KICKED, PAY, 'pass'],
      },
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => gone(view, 'Serra Angel', 1),
  },
]
