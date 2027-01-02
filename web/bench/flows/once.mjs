/** Plays whose questions hang together and are asked as one (docs/ui-abilities.md). Shaped as the flows of `table.mjs`. */
import { bo, duel, gone, life, on, tapped } from './told.mjs'

/** The commit from which the cards a cost needs are asked with their number, and targets of several kinds together. */
export const TOGETHER = '237876d8f'

/** The commit from which the cards a yes leads to are asked with it. */
export const CHOSEN_IS_YES = '237876d8f'

/** The commit from which a mode and a way to cast are asked with the targets they lead to. */
export const WITH_TARGETS = 'de3dde726'

/** The commit from which the one card a cost takes is asked with the target after it. */
export const PAID_AND_AIMED = 'de3dde726'

/** The commit from which that holds where a card on the table can be either. */
export const EITHER = '6c8a31a5e'

const PAY = 'owed button Confirm payment'
const CAST = /land|cast|play|main/i
const ABILITY = /card|ability|activat|use/i
const KINDS = ['Priority', 'ChooseTargets', 'PayMana']
const BO =
  'css [data-slot="player-targets"] button:has-text("Bo"), [data-slot="player-answers"] button:has-text("Bo")'
const MODES = 'css [data-slot="mode-list"] button >> nth=0'
const WAY = 'css [data-slot="option-list"] button >> nth=0'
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
        steps: ['hand Explosive Singularity', ...TAPS, 'button Confirm*', BO, PAY, 'pass'],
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
    id: 'artifact-and-its-target',
    goal: "Stop Bo's Hill Giant from blocking with Krark-Clan Ogre, sacrificing Mind Stone for it.",
    asks: ABILITY,
    weight: 2,
    kinds: ['Priority', 'ChooseCards', 'ChooseTargets', 'PayMana'],
    table: duel(
      { battlefield: ['Mountain*2', 'Krark-Clan Ogre', 'Sol Ring', 'Mind Stone'] },
      { ...bo, battlefield: ['Forest*3', 'Hill Giant', 'Grizzly Bears'] },
    ),
    ways: [
      {
        name: 'the card that pays, then the target',
        until: PAID_AND_AIMED,
        steps: ['card Krark-Clan Ogre @0', 'card Mind Stone @0', 'card Hill Giant @1', PAY, 'pass'],
      },
      {
        name: 'both in one question',
        since: PAID_AND_AIMED,
        steps: ['card Krark-Clan Ogre @0', 'card Mind Stone @0', 'card Hill Giant @1', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => gone(view, 'Mind Stone', 0) && on(view, 'Sol Ring', 0).length === 1,
  },
  {
    id: 'discard-and-its-target',
    goal: "Stop Bo's Hill Giant from blocking with Bola Warrior, discarding Forest for it.",
    asks: ABILITY,
    weight: 2,
    kinds: ['Priority', 'ChooseCards', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Forest', 'Serra Angel'], battlefield: ['Mountain*2', 'Bola Warrior'] },
      { ...bo, battlefield: ['Forest*3', 'Hill Giant', 'Grizzly Bears'] },
    ),
    ways: [
      {
        name: 'the card that pays, then the target',
        until: PAID_AND_AIMED,
        steps: ['card Bola Warrior @0', 'hand Forest', 'card Hill Giant @1', PAY, 'pass'],
      },
      {
        name: 'both in one question',
        since: PAID_AND_AIMED,
        steps: ['card Bola Warrior @0', 'hand Forest', 'card Hill Giant @1', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => on(view, 'Bola Warrior', 0).some(tapped),
  },
  {
    id: 'creature-and-a-player',
    goal: 'Deal 3 damage to Bo with Brion Stoutarm, sacrificing Hill Giant for it.',
    asks: ABILITY,
    weight: 2,
    kinds: ['Priority', 'ChooseCards', 'ChooseTargets', 'PayMana'],
    table: duel({ battlefield: ['Mountain*2', 'Brion Stoutarm', 'Grizzly Bears', 'Hill Giant'] }, bo),
    ways: [
      {
        name: 'the card that pays, then the target',
        until: PAID_AND_AIMED,
        steps: ['card Brion Stoutarm @0', 'card Hill Giant @0', BO, PAY, 'pass'],
      },
      {
        name: 'both in one question',
        since: PAID_AND_AIMED,
        steps: ['card Brion Stoutarm @0', 'card Hill Giant @0', BO, PAY, 'pass'],
      },
    ],
    fewest: { clicks: 4, questions: 2 },
    done: ({ view }) => gone(view, 'Hill Giant', 0) && life(view, 1) === 17,
  },
  {
    id: 'creature-pays-creature-aimed',
    goal: "Kill Bo's Llanowar Elves with Goblin Bombardment, sacrificing Centaur Courser for it.",
    asks: ABILITY,
    weight: 2,
    kinds: ['Priority', 'ChooseCards', 'ChooseTargets'],
    table: duel(
      { battlefield: ['Mountain*2', 'Goblin Bombardment', 'Centaur Courser', 'Hill Giant'] },
      { ...bo, battlefield: ['Forest*3', 'Llanowar Elves', 'Serra Angel'] },
    ),
    ways: [
      {
        name: 'the card that pays, then the target',
        until: EITHER,
        steps: ['card Goblin Bombardment @0', 'card Centaur Courser @0', 'card Llanowar Elves @1', 'pass'],
      },
      {
        name: 'both in one question',
        since: EITHER,
        steps: ['card Goblin Bombardment @0', 'card Centaur Courser @0', 'card Llanowar Elves @1', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 1 },
    done: ({ view }) => gone(view, 'Centaur Courser', 0) && gone(view, 'Llanowar Elves', 1),
  },
  {
    id: 'creature-pays-own-aimed',
    goal: 'Deal 1 damage to your own Hill Giant with Goblin Bombardment, sacrificing Centaur Courser for it.',
    asks: ABILITY,
    weight: 1,
    kinds: ['Priority', 'ChooseCards', 'ChooseTargets'],
    table: duel(
      { battlefield: ['Mountain*2', 'Goblin Bombardment', 'Centaur Courser', 'Hill Giant'] },
      { ...bo, battlefield: ['Forest*3', 'Grizzly Bears', 'Serra Angel'] },
    ),
    ways: [
      {
        name: 'the card that pays, then the target',
        until: EITHER,
        steps: ['card Goblin Bombardment @0', 'card Centaur Courser @0', 'card Hill Giant @0', 'pass'],
      },
      {
        name: 'both in one question',
        since: EITHER,
        steps: ['card Goblin Bombardment @0', 'card Centaur Courser @0', 'card Hill Giant @0', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 1 },
    done: ({ view }) =>
      gone(view, 'Centaur Courser', 0) &&
      on(view, 'Hill Giant', 0).some((one) => one.permanent?.damage === 1),
  },
]
