/** The flows of reading a card without playing or choosing it: a press that plays or chooses it by mistake fails them. */
import { bo, duel, last, on } from './told.mjs'

/** The commit from which a mouse held on a card reads it and the press that closes it does nothing else. */
const HELD = '9380e75ff'
/** The commit from which a right click keeps the card large beside its commands. */
const RIGHT = '64ab1cab0'
/** The commit from which R reads a card and the wheel over it scrolls its text. */
const WHEEL = '5e9f85434'

/** The rest of a card's text comes up under a finger. */
const SWIPE = 'swipe css [data-testid="card-preview"]'

/** Every way to read `target` to its last line: `lead` comes before it, `then` after it is closed. */
const reading = (target, lead = [], then = []) => {
  const close = then.length === 0 ? [] : ['key Escape']
  const way = (name, steps, more = {}) => ({
    name,
    ...more,
    steps: [...lead, ...steps, ...then],
    touch: [...lead, `hold ${target}`, SWIPE, ...close, ...then],
  })
  return [
    way('a press, which plays or chooses it', [`rest ${target}`, target], { until: HELD }),
    way('hold', [`hold ${target}`, ...close], { since: HELD }),
    way('right click', [`right ${target}`, ...close], { since: RIGHT }),
    way('the wheel', [`rest ${target}`, `wheel ${target}`], { since: WHEEL }),
    way('the key', [`rest ${target}`, 'key r', ...close], { since: WHEEL }),
  ]
}

export const READING = [
  {
    id: 'read-hand-card',
    goal: 'Read Icatian Infantry in your hand to its last line without casting it.',
    asks: /land|cast|play|main/i,
    weight: 3,
    kinds: ['Priority'],
    table: duel({ hand: ['Icatian Infantry', 'Plains'], battlefield: ['Plains*3'] }),
    ways: reading('hand Icatian Infantry'),
    fewest: { clicks: 1, questions: 1 },
    done: ({ read, answers }) => read.includes('Icatian Infantry') && last(answers, 'Priority') === undefined,
  },
  {
    id: 'read-target',
    goal: 'Cast Lightning Bolt. Before you choose, read Wall of Caltrops to its last line, then hit Grizzly Bears.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets'],
    table: duel(
      { hand: ['Lightning Bolt', 'Forest'], battlefield: ['Mountain*3'] },
      { ...bo, battlefield: ['Forest*4', 'Wall of Caltrops', 'Grizzly Bears'] },
    ),
    ways: reading(
      'card Wall of Caltrops @1',
      ['hand Lightning Bolt'],
      ['card Grizzly Bears @1', 'button Confirm*', 'pass'],
    ),
    fewest: { clicks: 3, questions: 2 },
    done: ({ read, view }) =>
      read.includes('Wall of Caltrops') &&
      on(view, 'Grizzly Bears', 1).length === 0 &&
      on(view, 'Wall of Caltrops', 1).length === 1,
  },
  {
    id: 'read-in-search',
    goal: 'Cast Buried Alive. Read Icatian Infantry in the search to its last line, then put only Hill Giant into your graveyard.',
    asks: /land|cast|play|main/i,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Buried Alive'],
      battlefield: ['Swamp*3'],
      library: ['Icatian Infantry', 'Hill Giant', 'Craw Wurm', 'Grizzly Bears', 'Swamp*12'],
    }),
    ways: reading(
      'pick Icatian Infantry',
      ['hand Buried Alive', 'button Confirm*'],
      ['pick Hill Giant', 'button Confirm*'],
    ),
    fewest: { clicks: 4, questions: 3 },
    done: ({ read, view }) => {
      const buried = view.objects.filter((one) => ['Hill Giant', 'Icatian Infantry'].includes(one.name))
      return read.includes('Icatian Infantry') && buried.length === 1 && buried[0].name === 'Hill Giant'
    },
  },
  {
    id: 'card-commands',
    goal: 'Put a +1/+1 counter on your Grizzly Bears by hand.',
    asks: /land|cast|play|main/i,
    weight: 1,
    kinds: ['Priority'],
    table: duel({ hand: ['Forest'], battlefield: ['Forest*2', 'Grizzly Bears'] }),
    steps: ['right card Grizzly Bears @0', 'menuitem Add a +1/+1 counter'],
    touch: [
      'hold card Grizzly Bears @0',
      'css [data-slot="preview-commands"]',
      'menuitem Add a +1/+1 counter',
    ],
    fewest: { clicks: 2, questions: 1 },
    done: ({ view }) => on(view, 'Grizzly Bears', 0).some((one) => JSON.stringify(one).includes('"+1/+1"')),
  },
]
