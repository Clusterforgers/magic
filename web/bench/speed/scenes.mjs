/** The tables the speed run plays on: the ten most common moves of a four-seat Commander game in its middle. */

const LANDS = ['Forest*3', 'Mountain*2', 'Command Tower']
const BOARD = [
  'Sol Ring',
  'Llanowar Elves',
  'Centaur Courser',
  'Hill Giant',
  'Grizzly Bears',
  'Lightning Greaves',
]
const rival = (land, ...extra) => ({
  hand: [`${land}*3`],
  battlefield: [`${land}*6`, 'Sol Ring', 'Silvercoat Lion', 'Centaur Courser', 'Hill Giant', ...extra],
  graveyard: ['Doom Blade', land],
  library: [`${land}*30`],
})
const table = (hand, at = [5, 0, 'Main1'], extra = [], rest = {}) => ({
  format: 'commander',
  at,
  seats: [
    {
      hand: [...hand, 'Craw Wurm', 'Giant Growth', 'Forest', 'Doom Blade', 'Hill Giant'],
      battlefield: [...LANDS, ...BOARD, ...extra],
      graveyard: ['Doom Blade', 'Forest', 'Giant Growth'],
      library: ['Forest*4', 'Mountain*2', 'Grizzly Bears*3', 'Forest*20'],
    },
    rival('Plains', 'Serra Angel'),
    rival('Island'),
    rival('Swamp', 'Dregscape Zombie'),
  ],
  ...rest,
})

/** `shows` stands once the question is there, the main button when left out; `steps` lead up to the move unmeasured, `press` is the move; `touch` where a phone has another path. */
export const MOVES = [
  { id: 'land', table: table([]), steps: [], press: 'hand Forest' },
  { id: 'cast', table: table(['Grizzly Bears']), steps: [], press: 'hand Grizzly Bears' },
  { id: 'pay', table: table(['Grizzly Bears']), steps: ['hand Grizzly Bears'], press: 'button Confirm*' },
  {
    id: 'resolve',
    table: table(['Grizzly Bears']),
    steps: ['hand Grizzly Bears', 'button Confirm*'],
    press: 'css [data-slot="primary-action"]',
  },
  {
    id: 'target',
    table: table(['Lightning Bolt']),
    steps: ['hand Lightning Bolt'],
    press: 'button Bo*',
  },
  {
    id: 'attack',
    table: table([], [5, 0, 'BeginCombat']),
    shows: 'button Attack with all|Choose all*|All',
    steps: [],
    press: 'card Centaur Courser @0',
  },
  { id: 'pass', table: table([]), steps: [], press: 'css [data-slot="primary-action"]' },
  {
    id: 'turn',
    table: table([], [5, 0, 'Main2']),
    steps: [],
    press: 'button End turn*',
    touchSteps: ['button More ways to pass'],
    touch: 'menuitem End turn*',
  },
  {
    id: 'search',
    table: table([], [5, 0, 'Main1'], ['Evolving Wilds']),
    steps: ['card Evolving Wilds @0'],
    // A phone folds your lands into one button.
    touchSteps: ['button Show You*', 'card Evolving Wilds @0'],
    press: 'css [data-slot="primary-action"]',
  },
  {
    id: 'trigger',
    table: table(['Elvish Visionary']),
    steps: ['hand Elvish Visionary', 'button Confirm*'],
    press: 'css [data-slot="primary-action"]',
  },
]

/** The table the load runs open. */
export const LOAD_TABLE = table([])
