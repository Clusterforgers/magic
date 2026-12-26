/** The held-back flows: chosen like those of `table.mjs` and `screens.mjs`, and not shown to the people who build. */
import { attackWith, castAt } from '../lib/table.mjs'
import { madeAtOnce } from './paid.mjs'

const on = (view, name, seat) =>
  view.objects.filter((one) => one.zone === 'Battlefield' && one.name === name && one.controller === seat)
const buried = (view, name, seat) =>
  view.objects.filter((one) => one.name === name && one.zone.Graveyard === seat)
const life = (view, seat) => view.players[seat].life
const last = (answers, kind) =>
  answers.filter((one) => typeof one === 'object' && one[kind] !== undefined).at(-1)?.[kind]
const says = async (page, words) => (await page.getByText(words).filter({ visible: true }).count()) > 0
const MAIN = /land|cast|play|main/i
const THEIR_ATTACK = [6, 1, 'BeginCombat']
const OWN_COMBAT = [5, 0, 'BeginCombat']
const PAY = ['button Pay for me', 'button Confirm*', 'pass']

const FLOWS = [
  {
    id: 'kill-across-table',
    goal: "Destroy Di's Hill Giant with Murder.",
    asks: MAIN,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: {
      format: 'commander',
      seats: [
        { hand: ['Murder', 'Swamp'], battlefield: ['Swamp*4', 'Silvercoat Lion'] },
        { battlefield: ['Forest*4', 'Centaur Courser'] },
        { battlefield: ['Island*4', 'Silvercoat Lion'] },
        { battlefield: ['Mountain*4', 'Goblin Piker', 'Hill Giant'] },
      ],
    },
    steps: ['hand Murder', 'card Hill Giant @3', ...PAY],
    touch: ['hand Murder', 'button Hill Giant 3/3 (Di)*', ...PAY],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => buried(view, 'Hill Giant', 3).length === 1,
  },
  {
    id: 'land-then-spell',
    goal: 'Play a land, then cast Centaur Courser.',
    asks: MAIN,
    weight: 3,
    kinds: ['Priority', 'PayMana'],
    table: {
      seats: [
        { hand: ['Forest', 'Centaur Courser', 'Craw Wurm'], battlefield: ['Forest*2'] },
        { battlefield: ['Island*3'] },
      ],
    },
    steps: ['hand Forest', 'hand Centaur Courser', ...PAY],
    fewest: { clicks: 2, questions: 1 },
    done: ({ view }) => on(view, 'Centaur Courser', 0).length === 1,
  },
  {
    id: 'sacrifice-ability',
    goal: 'Use Goblin Bombardment: sacrifice your Goblin Piker to deal 1 damage to Bo.',
    asks: MAIN,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'ChooseCards'],
    table: {
      seats: [
        {
          hand: ['Craw Wurm'],
          battlefield: ['Mountain*3', 'Goblin Bombardment', 'Goblin Piker', 'Hill Giant'],
        },
        { battlefield: ['Island*3', 'Silvercoat Lion'] },
      ],
    },
    ways: [
      {
        name: 'the player on the table',
        until: '1647ade9a',
        steps: ['card Goblin Bombardment @0', 'card Goblin Piker @0', 'player 1', 'pass'],
        touch: ['card Goblin Bombardment @0', 'pick Goblin Piker', 'pick Goblin Piker', 'player 1', 'pass'],
      },
      {
        name: 'the player among the answers',
        since: '1647ade9a',
        until: '4f76190bc',
        steps: ['card Goblin Bombardment @0', 'card Goblin Piker @0', 'player 1', 'pass'],
        touch: ['card Goblin Bombardment @0', 'pick Goblin Piker', 'button Bo', 'pass'],
      },
      {
        name: 'the creature on the board of a phone too',
        since: '4f76190bc',
        steps: ['card Goblin Bombardment @0', 'card Goblin Piker @0', 'player 1', 'pass'],
        touch: ['card Goblin Bombardment @0', 'card Goblin Piker @0', 'button Bo', 'pass'],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => life(view, 1) === 19 && on(view, 'Hill Giant', 0).length === 1,
  },
  {
    id: 'shoot-attacker',
    goal: "Bo's Goblin Piker attacks you. Kill it with Lightning Bolt before you block.",
    asks: /cast|play|pass|respond|attack|combat/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: {
      at: THEIR_ATTACK,
      seats: [
        { hand: ['Lightning Bolt', 'Craw Wurm'], battlefield: ['Mountain*3'] },
        { battlefield: ['Mountain*4', 'Goblin Piker', 'Hill Giant'] },
      ],
    },
    across: { 1: [attackWith('Goblin Piker')] },
    steps: ['hand Lightning Bolt', 'card Goblin Piker @1', ...PAY],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => buried(view, 'Goblin Piker', 1).length === 1 && life(view, 0) === 20,
  },
  {
    id: 'attack-two-of-three',
    goal: 'Attack with Hill Giant and Craw Wurm. Keep Goblin Piker home.',
    asks: /attack/i,
    weight: 3,
    kinds: ['DeclareAttackers'],
    table: {
      at: OWN_COMBAT,
      seats: [
        { hand: ['Mountain'], battlefield: ['Mountain*3', 'Hill Giant', 'Goblin Piker', 'Craw Wurm'] },
        { battlefield: ['Island*3'] },
      ],
    },
    steps: ['card Hill Giant @0', 'card Craw Wurm @0', 'button Confirm*', 'pass'],
    fewest: { clicks: 3, questions: 1 },
    done: ({ view }) => life(view, 1) === 11,
  },
  {
    id: 'block-two-attackers',
    goal: "Block Bo's Hill Giant with Craw Wurm and Bo's Goblin Piker with Centaur Courser.",
    asks: /block/i,
    weight: 2,
    kinds: ['DeclareBlockers'],
    table: {
      at: THEIR_ATTACK,
      seats: [
        { hand: ['Forest'], battlefield: ['Forest*3', 'Craw Wurm', 'Centaur Courser'] },
        { battlefield: ['Mountain*4', 'Hill Giant', 'Goblin Piker'] },
      ],
    },
    across: { 1: [attackWith('Hill Giant', 'Goblin Piker')] },
    steps: [
      'card Craw Wurm @0',
      'card Hill Giant @1',
      'card Centaur Courser @0',
      'card Goblin Piker @1',
      'button Confirm*',
      'pass',
    ],
    fewest: { clicks: 5, questions: 1 },
    done: ({ view }) =>
      buried(view, 'Hill Giant', 1).length === 1 && buried(view, 'Goblin Piker', 1).length === 1,
  },
  {
    id: 'take-from-hand',
    goal: 'Cast Duress on Bo and make Bo throw away Counterspell.',
    asks: MAIN,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana', 'ChooseCards'],
    table: {
      seats: [
        { hand: ['Duress', 'Swamp'], battlefield: ['Swamp*3'] },
        { hand: ['Counterspell', 'Opt', 'Hill Giant', 'Island'], battlefield: ['Island'] },
      ],
    },
    steps: [
      'hand Duress',
      'player 1',
      'button Pay for me',
      'button Confirm*',
      'pick Counterspell',
      'button Confirm*',
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => buried(view, 'Counterspell', 1).length === 1,
  },
  {
    id: 'scry-two',
    goal: 'Cast Preordain. Keep Serra Angel on top and put the Plains on the bottom.',
    asks: MAIN,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'Scry'],
    table: {
      seats: [
        {
          hand: ['Preordain', 'Island'],
          battlefield: ['Island*3', 'Plains*3'],
          library: ['Plains', 'Serra Angel', 'Island*10'],
        },
        { battlefield: ['Forest*3'] },
      ],
    },
    steps: [
      'hand Preordain',
      'button Pay for me',
      'button Confirm*',
      'button Send Plains*',
      'button Confirm*',
    ],
    fewest: { clicks: 3, questions: 2 },
    done: ({ answers }) => last(answers, 'Scry')?.bottom?.length === 1,
  },
  {
    id: 'two-modes',
    goal: "Use Kolaghan's Command to destroy Bo's Bonesplitter and deal 2 damage to Bo's Goblin Piker.",
    asks: MAIN,
    weight: 1,
    kinds: ['Priority', 'ChooseMode', 'ChooseTargets', 'PayMana'],
    table: {
      seats: [
        { hand: ["Kolaghan's Command", 'Swamp'], battlefield: ['Swamp*2', 'Mountain*2'] },
        { battlefield: ['Mountain*4', 'Bonesplitter', 'Goblin Piker', 'Hill Giant'] },
      ],
    },
    steps: [
      "hand Kolaghan's Command",
      'row Destroy target artifact',
      'row deals 2 damage',
      'card Bonesplitter @1',
      'card Goblin Piker @1',
      ...PAY,
    ],
    fewest: { clicks: 5, questions: 3 },
    done: ({ view }) =>
      buried(view, 'Bonesplitter', 1).length === 1 && buried(view, 'Goblin Piker', 1).length === 1,
  },
  {
    id: 'aura-on-theirs',
    goal: "Stop Bo's Craw Wurm from attacking: put Pacifism on it.",
    asks: MAIN,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: {
      seats: [
        { hand: ['Pacifism', 'Plains'], battlefield: ['Plains*3', 'Silvercoat Lion'] },
        { battlefield: ['Forest*6', 'Craw Wurm', 'Grizzly Bears'] },
      ],
    },
    steps: ['hand Pacifism', 'card Craw Wurm @1', ...PAY],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => on(view, 'Pacifism', 0)[0]?.attached_to === on(view, 'Craw Wurm', 1)[0]?.id,
  },
  {
    id: 'let-theirs-die',
    goal: "Bo aims Murder at your Craw Wurm. You can't stop it. Let it happen.",
    asks: /respond|murder|cast|resolve|play/i,
    weight: 3,
    kinds: ['Priority'],
    table: {
      at: [6, 1, 'Main1'],
      seats: [
        { hand: ['Giant Growth', 'Forest'], battlefield: ['Forest*3', 'Craw Wurm'] },
        { hand: ['Murder'], battlefield: ['Swamp*4'] },
      ],
    },
    across: { 1: castAt('Murder', 'Craw Wurm') },
    steps: ['pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => buried(view, 'Craw Wurm', 0).length === 1,
  },
  {
    id: 'brew-new-deck',
    goal: 'Start building a new deck from nothing.',
    asks: /deck/i,
    weight: 2,
    dev: true,
    path: '/dev/decks',
    steps: ['button New deck'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page, url }) =>
      /^\/decks\/./.test(url.pathname) || (await page.locator('[role="dialog"]:visible').count()) > 0,
  },
  {
    id: 'invite-link',
    goal: 'Copy the link that invites a friend to this game.',
    asks: /ready|deck|wait|lobby|invite/i,
    weight: 3,
    dev: true,
    path: '/dev/lobby?invites=1',
    steps: ['button Copy invite link*|Copy link*'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => says(page, /copied/i),
  },
  {
    id: 'builder-remove',
    goal: 'Take one Lightning Bolt out of this deck.',
    asks: /deck|card/i,
    weight: 2,
    dev: true,
    path: '/dev/builder?deck=mixed',
    shows: 'button Remove one Lightning Bolt*',
    steps: ['button Remove one Lightning Bolt*'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) =>
      (await says(page, /44 cards/)) || (await page.getByRole('button', { name: 'Deck 44' }).count()) > 0,
  },
  {
    id: 'replay-end',
    goal: 'You are watching a finished game. Jump to its end.',
    asks: /replay|step|watch|game/i,
    weight: 1,
    dev: true,
    path: '/dev/replay?game=commander',
    shows: 'button Step forward',
    steps: ['button Last*|Go to the end*|Jump to the end*|End*'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => {
      const at = page.getByLabel('Step', { exact: true }).first()
      const [now, end] = [
        await at.inputValue().catch(() => '0'),
        await at.getAttribute('max').catch(() => '-'),
      ]
      return now === end
    },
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

/** The flows whose lands pay in one way only: their first Confirm pays. */
const ONE_WAY = ['kill-across-table', 'land-then-spell', 'shoot-attacker', 'take-from-hand', 'scry-two', 'aura-on-theirs']

export const HOLDOUT = FLOWS.map(withPaymentLaidOut).map((flow) => (ONE_WAY.includes(flow.id) ? madeAtOnce(flow, [0]) : flow))
