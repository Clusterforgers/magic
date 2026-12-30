/**
 * The late game: crowded four-seat boards from the decks of the repository (`crates/mtg-campaign/content/decks`:
 * Goblin Storm, Squirreled Away, Blood Rites), with tokens the game itself made.
 */
import { activate, castAt } from '../lib/table.mjs'
import { gone, last, life, on, tapped } from './told.mjs'

/** Goblin Storm on turn 12: with Goblin Chieftain the tokens Krenko makes may attack at once. */
const GOBLINS = {
  hand: ['Lightning Bolt', 'Goblin Matron', 'Empty the Warrens'],
  battlefield: [
    'Mountain*10',
    'Sol Ring',
    'Ruby Medallion',
    'Skullclamp',
    'Goblin Bombardment',
    'Krenko, Mob Boss',
    'Goblin Chieftain',
    'Goblin Warchief',
    'Goblin Trashmaster',
    'Skirk Prospector',
    'Searslicer Goblin',
    'Mogg War Marshal',
    'Goblin Lackey',
    'Impulsive Pilferer',
  ],
  graveyard: ['Dragon Fodder', "Krenko's Command", 'Seething Song'],
}
/** The same with fifteen Goblins, so that Krenko makes fifteen more. */
const HORDE = [
  ...GOBLINS.battlefield,
  'Goblin Bushwhacker*2',
  'Pashalik Mons',
  'Siege-Gang Lieutenant',
  'Rundvelt Hordemaster',
  'Goblin Piker',
]
/** Squirreled Away on turn 12. */
const SQUIRRELS = {
  hand: ['Forest*3'],
  battlefield: [
    'Forest*5',
    'Swamp*5',
    'Sol Ring',
    'Golgari Signet',
    'Squirrel Sovereign',
    'Ravenous Squirrel*3',
    'Arasta of the Endless Web',
    'Deep Forest Hermit',
    'Poison-Tip Archer',
    'Haywire Mite',
    'Nested Shambler*2',
    'Gilded Goose',
    'Skullclamp',
  ],
  graveyard: ['Putrefy', 'Chatterstorm'],
}
/** Blood Rites on turn 12. */
const VAMPIRES = {
  hand: ['Swamp*3'],
  battlefield: [
    'Swamp*5',
    'Plains*5',
    'Sol Ring',
    'Orzhov Signet',
    'Legion Lieutenant',
    'Sanctum Seeker',
    'Oathsworn Vampire',
    'Martyr of Dusk*3',
    'Indulgent Aristocrat',
    'Bloodghast',
    'Drana, Liberator of Malakir',
    'Swiftfoot Boots',
  ],
  graveyard: ['Swords to Plowshares', 'Utter End'],
}
/** A quiet board of creatures without abilities that matter here. */
const BEARS = {
  hand: ['Forest*3'],
  battlefield: [
    'Forest*10',
    'Grizzly Bears*4',
    'Centaur Courser*4',
    'Craw Wurm*2',
    'Llanowar Elves*3',
    'Bonesplitter',
  ],
}
/** Eight cards that trigger at the beginning of your upkeep, each with something else to do. */
const UPKEEP = [
  'Colossal Majesty',
  'Verdant Force',
  'Assemble the Legion',
  'Staff of Nin',
  'Dragonmaster Outcast',
  'Phyrexian Arena',
  "Lifecrafter's Bestiary",
  'Endless Ranks of the Dead',
]
const ARENA = UPKEEP.indexOf('Phyrexian Arena')
const commander = (seats, at) => ({ format: 'commander', seats, at })

/** Makes a wave of Goblin tokens with Krenko. */
const WAVE = activate('Krenko, Mob Boss', 0)
/** Attacks `player` with the first `count` creatures called `name` that may. */
const attackSome = (name, count, player) => ({
  on: 'DeclareAttackers',
  answer: (options, seat) => ({
    DeclareAttackers: options.attackers
      .filter((option) => seat.named(name, [option.object]) !== undefined)
      .slice(0, count)
      .map((option) => [option.object, option.defenders.find((one) => one.Player === player)]),
  }),
})
const tokens = (view, name, seat) => on(view, name, seat).filter((one) => one.kind === 'Token')
const PAY = 'button Confirm*'
/** The next Goblin token of yours that is not in the attack. */
const HOME = 'css [data-seat-area="0"] button[aria-label^="Goblin,"][aria-pressed="false"]'
/** The next Centaur Courser of yours that blocks nothing. */
const BLOCKER_PILE = 'css [data-seat-area="0"] button[aria-label*="Centaur Courser"][aria-pressed="false"]'
const ATTACKER_PILE = 'css [data-seat-area="1"] button[data-pile][aria-label*="× Goblin, "]'
const BLOCKER = 'css [data-seat-area="0"] button[aria-label^="Centaur Courser"][aria-pressed="false"]'
const mine = (answers) => last(answers, 'DeclareAttackers') ?? []
const at = (attackers, player) => attackers.filter(([, target]) => target.Player === player).length

/** The commit that lets one answer stand for all equal triggers. */
const ONE_ANSWER = '4b2224198'

/** The commit that keeps equal creatures in one pile while attackers and blockers are declared. */
const PILES = '4b2224198'

export const LATE = [
  {
    id: 'late-equip-token',
    goal: 'Put Skullclamp on one of your Goblin tokens that has already attacked (a tapped one).',
    asks: /land|cast|play|main|abilit|equip/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: commander([GOBLINS, BEARS, SQUIRRELS, VAMPIRES], [45, 0, 'Main1']),
    lead: {
      until: { kind: 'Priority', step: 'Main2' },
      lines: [...WAVE, attackSome('Goblin', 5, 3)],
    },
    steps: [
      'card Skullclamp @0',
      'css [data-seat-area="0"] button[data-object-id][data-tapped][aria-label^="Goblin,"]',
      PAY,
      'pass',
    ],
    touch: ['card Skullclamp @0', 'css button[data-candidate][aria-label*="tapped"]', PAY, 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => {
      const clamp = on(view, 'Skullclamp', 0)[0]
      return tokens(view, 'Goblin', 0).some((one) => one.id === clamp?.attached_to && tapped(one))
    },
  },
  {
    id: 'late-upkeep',
    goal: 'Eight of your cards trigger at once. Let Phyrexian Arena happen first; the rest may keep their order.',
    asks: /order|trigger|first/i,
    weight: 2,
    kinds: ['OrderTriggers', 'YesNo'],
    table: commander(
      [
        {
          hand: ['Swamp', 'Lightning Bolt'],
          battlefield: ['Swamp*5', 'Mountain*5', 'Sol Ring', ...UPKEEP],
        },
        BEARS,
        SQUIRRELS,
        VAMPIRES,
      ],
      [44, 3, 'End'],
    ),
    lead: { until: { kind: 'OrderTriggers' }, lines: [] },
    steps: [...Array(2).fill(`css button[data-entry="${ARENA}"][data-move="up"]`), 'button Confirm*'],
    touch: [`css [data-slot="trigger-row"][data-entry="${ARENA}"]`, 'button Confirm*'],
    fewest: { clicks: 2, questions: 1 },
    done: ({ answers }) => last(answers, 'OrderTriggers')?.at(-1) === ARENA,
  },
  {
    id: 'late-stack',
    goal: "Six spells wait on the stack. Cy's Swords to Plowshares would exile your Krenko: counter it.",
    asks: /land|cast|play|respond|resolve|stack|pass/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: commander(
      [
        {
          ...GOBLINS,
          hand: ['Counterspell', 'Goblin Matron'],
          battlefield: [...GOBLINS.battlefield, 'Island*3'],
        },
        { ...BEARS, hand: ['Giant Growth', 'Craw Wurm'], battlefield: [...BEARS.battlefield] },
        { ...VAMPIRES, hand: ['Swords to Plowshares', 'Doom Blade'] },
        { ...SQUIRRELS, hand: ['Putrefy', 'Giant Growth'] },
      ],
      [45, 1, 'Main1'],
    ),
    across: {
      1: [...castAt('Craw Wurm'), ...castAt('Giant Growth', 'Grizzly Bears')],
      2: [...castAt('Doom Blade', 'Craw Wurm'), ...castAt('Swords to Plowshares', 'Krenko, Mob Boss')],
      3: [...castAt('Putrefy', 'Goblin Warchief'), ...castAt('Giant Growth', 'Squirrel Sovereign')],
    },
    lead: { until: { kind: 'Priority' }, lines: [] },
    steps: ['hand Counterspell', 'row Swords to Plowshares', PAY, 'button Resolve', 'button Resolve'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => view.players[2].graveyard.cards?.length === 3 && !gone(view, 'Krenko, Mob Boss', 0),
  },
  {
    id: 'what-came',
    goal: "One creature came onto Di's board since your last turn. Destroy it with Lightning Bolt.",
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority', 'ChooseTargets'],
    table: commander(
      [
        { hand: ['Lightning Bolt', 'Mountain*2'], battlefield: ['Mountain*8', 'Goblin Chieftain'] },
        { ...BEARS, hand: ['Grizzly Bears', 'Forest*2'] },
        { ...SQUIRRELS, hand: ['Llanowar Elves', 'Forest*2'] },
        {
          ...VAMPIRES,
          hand: ['Bloodghast', 'Swamp*2'],
          battlefield: VAMPIRES.battlefield.filter((name) => name !== 'Bloodghast'),
        },
      ],
      [44, 3, 'End'],
    ),
    // A whole turn of yours goes by first, so that there is one to look back to.
    lead: { until: { kind: 'Priority', step: 'Main1', own: true, turn: 49 } },
    across: { 1: castAt('Grizzly Bears'), 2: castAt('Llanowar Elves'), 3: castAt('Bloodghast') },
    steps: ['hand Lightning Bolt', 'card Bloodghast'],
    touch: ['hand Lightning Bolt', 'css button[data-candidate][aria-label*="Bloodghast"]'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Bloodghast', 3),
  },
  {
    id: 'late-attack',
    goal: 'Attack Bo with six Goblin tokens, Cy with five and Di with the other four. Keep everything else home.',
    asks: /attack/i,
    weight: 2,
    kinds: ['DeclareAttackers'],
    table: commander(
      [
        {
          ...GOBLINS,
          battlefield: HORDE,
        },
        BEARS,
        SQUIRRELS,
        VAMPIRES,
      ],
      [45, 0, 'Main1'],
    ),
    lead: { until: { kind: 'DeclareAttackers' }, lines: WAVE },
    ways: [
      {
        name: 'one by one',
        until: PILES,
        steps: [
          ...Array(7).fill(HOME),
          'player 2',
          ...Array(5).fill(HOME),
          'player 3',
          ...Array(3).fill(HOME),
          'button Confirm attack*',
        ],
        touch: [
          ...Array(6).fill(HOME),
          'radio Cy',
          ...Array(5).fill(HOME),
          'radio Di',
          ...Array(4).fill(HOME),
          'button Confirm attack*',
        ],
      },
      {
        name: 'the pile, split',
        since: PILES,
        steps: [
          'card 15 × Goblin',
          'button Split the 15*',
          'button One Goblin more*',
          'button Confirm attack*',
        ],
      },
    ],
    fewest: { clicks: 7, questions: 1 },
    done: ({ answers }) =>
      at(mine(answers), 1) === 6 && at(mine(answers), 2) === 5 && at(mine(answers), 3) === 4,
  },
  {
    id: 'late-block',
    goal: 'Bo attacks you with fifteen Goblin tokens. Block three of them with your three Centaur Coursers.',
    asks: /block/i,
    weight: 2,
    kinds: ['DeclareBlockers'],
    table: commander([BEARS, { ...GOBLINS, battlefield: HORDE }, SQUIRRELS, VAMPIRES], [45, 1, 'Main1']),
    across: { 1: [...WAVE, attackSome('Goblin', 15, 0)] },
    lead: { until: { kind: 'DeclareBlockers' }, lines: [] },
    ways: [
      {
        name: 'one of a row',
        until: PILES,
        steps: [
          BLOCKER,
          'card Goblin, @1 #1',
          BLOCKER,
          'card Goblin, @1 #2',
          BLOCKER,
          'card Goblin, @1 #3',
          'button Confirm*',
        ],
      },
      {
        name: 'one of a pile',
        since: PILES,
        steps: [...Array(3).fill([BLOCKER_PILE, ATTACKER_PILE]).flat(), 'button Confirm*'],
      },
    ],
    fewest: { clicks: 7, questions: 1 },
    done: ({ answers }) => new Set(last(answers, 'DeclareBlockers')?.map(([, to]) => to)).size === 3,
  },
  {
    id: 'late-wipe',
    goal: 'Cast Blasphemous Act. Each creature that dies triggers your Blood Artist: aim every one at Bo.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseTargets'],
    comes: 15_000,
    table: commander(
      [
        {
          hand: ['Blasphemous Act', 'Swamp'],
          battlefield: ['Mountain*6', 'Swamp*4', 'Sol Ring', 'Blood Artist', 'Goblin Piker*3'],
        },
        { ...BEARS, battlefield: ['Forest*10', 'Grizzly Bears*4', 'Centaur Courser*2', 'Bonesplitter'] },
        { battlefield: ['Island*8', 'Silvercoat Lion*3'] },
        { battlefield: ['Plains*8', 'Silvercoat Lion*2'] },
      ],
      [45, 0, 'Main1'],
    ),
    ways: [
      { name: 'one by one', steps: ['hand Blasphemous Act', PAY, ...Array(15).fill('button Bo')] },
      {
        name: 'one answer for all',
        since: ONE_ANSWER,
        steps: ['hand Blasphemous Act', PAY, 'radio All 15*', 'button Bo'],
      },
    ],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => life(view, 1) === 40 - 15,
  },
  {
    id: 'late-yes',
    goal: "Krenko made nine Goblins. Di's Charismatic Conqueror asks for each: tap them all, so that Di gets no Vampire.",
    asks: /tap|vampire/i,
    weight: 3,
    kinds: ['YesNo'],
    comes: 15_000,
    table: commander(
      [
        GOBLINS,
        BEARS,
        SQUIRRELS,
        { ...VAMPIRES, battlefield: [...VAMPIRES.battlefield, 'Charismatic Conqueror'] },
      ],
      [45, 0, 'Main1'],
    ),
    lead: { until: { kind: 'YesNo' }, lines: WAVE },
    ways: [
      {
        name: 'resolve after each',
        until: ONE_ANSWER,
        steps: Array.from({ length: 17 }, (_, index) => (index % 2 === 0 ? 'button Yes*' : 'button Resolve')),
      },
      {
        name: 'pass the trigger from then on',
        until: ONE_ANSWER,
        steps: ['button Yes*', 'button Auto-pass this trigger*', ...Array(8).fill('button Yes*')],
      },
      { name: 'one answer for all', since: ONE_ANSWER, steps: ['button Yes*|Tap Goblin*'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) =>
      tokens(view, 'Goblin', 0).filter(tapped).length === 9 && on(view, 'Vampire', 3).length === 0,
  },
]
