/** The precons of an evening, read from the lists of the Delves content, and the tables they make. */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { record } from '../lib/table.mjs'

const LISTS = path.resolve(import.meta.dirname, '../../../crates/mtg-campaign/content/decks')

/** The decks, each from another set; `swap` names a land for a card that has no record or is not played in full. */
export const DECKS = [
  { list: 'fdc-calling-all-angels' },
  { list: 'lcc-veloci-ramp-tor', swap: { 'Wayta, Trainer Prodigy': 'Forest' } },
  { list: 'lcc-explorers-of-the-deep' },
  { list: 'sld-goblin-storm' },
  { list: 'fdc-wretched-ranks' },
  { list: 'c14-peer-through-time', swap: { 'Infinite Reflection': 'Island' } },
]

/** The commander and the cards of a deck, as `table.mjs` names them. */
export function deck({ list, swap = {} }) {
  const read = JSON.parse(readFileSync(path.join(LISTS, `${list}.json`), 'utf8'))
  const [commander] = read.commander
  const cards = read.cards.filter(([name]) => name !== commander)
  return { commanders: [commander], library: cards.map(([name, count]) => `${swap[name] ?? name}*${count}`) }
}

const JUDGED = readFileSync(
  path.resolve(import.meta.dirname, '../../../crates/mtg-testkit/tests/fixtures/judge_tables.tsv'),
  'utf8',
).split('\n')

/** Whether the bench knows the card `name`. */
const known = (name) => {
  try {
    return record(name) !== undefined
  } catch {
    return false
  }
}

/** The four decks of one of the judged games, without the cards that have no record; `lands` names a land for each that is not played in full. */
const judged = (game, lands) =>
  JUDGED.filter((line) => line.startsWith(`${game}\t`)).map((line) => {
    const [, , , commanders, cards] = line.split('\t')
    return {
      commanders: commanders.split('|'),
      library: cards
        .split('|')
        .map((card) => lands[card] ?? card.replace(/^(\d+)× (.*)$/, '$2*$1'))
        .filter((card) => known(card.replace(/\*\d+$/, ''))),
    }
  })

/** Four decks built for what they do: sacrifice, blink, copies, counters. */
const BUILT = judged(18, { Clockspinning: 'Island' })

/** Four decks that make tokens of many kinds and sacrifice them. */
const TOKENS = judged(29, {
  'Campsite Cuisine': 'Forest',
  'Genesis of the Daleks': 'Swamp',
  'Archfiend of Spite': 'Swamp',
})

/** The heads of a duel, sixty cards each: green and red creatures against white and blue flyers and answers. */
const DUEL = [
  'Forest*13|Mountain*9|Evolving Wilds*2|Llanowar Elves*4|Grizzly Bears*4|Wood Elves*3|Kitchen Finks*3|Bloodbraid Elf*3|Acidic Slime*2|Lightning Bolt*4|Giant Growth*3|Prey Upon*2|Bonesplitter*2|Loxodon Warhammer*2|Garruk Wildspeaker*1|Banefire*1|Inferno Titan*2',
  'Plains*12|Island*12|Serra Angel*4|Charming Prince*4|Flickerwisp*4|Mulldrifter*4|Reflector Mage*4|Snapcaster Mage*2|Counterspell*3|Pacifism*3|Swords to Plowshares*3|Preordain*3|Fact or Fiction*1|Wrath of God*1',
].map((list) => ({ commanders: [], library: list.split('|') }))

const precon = (from, count) =>
  Array.from({ length: count }, (_, place) => deck(DECKS[(from + place) % DECKS.length]))

/** What each kind of evening puts on the table: the decks from the person's on, and what the table itself holds. */
export const KINDS = {
  commander: (from) => ({ format: 'commander', seats: precon(from, 4) }),
  built: (from) => ({
    format: 'commander',
    seats: BUILT.map((_, place) => BUILT[(from + place) % BUILT.length]),
  }),
  tokens: (from) => ({
    format: 'commander',
    seats: TOKENS.map((_, place) => TOKENS[(from + place) % TOKENS.length]),
  }),
  duel: (from) => ({ format: 'normal', seats: [DUEL[from % 2], DUEL[(from + 1) % 2]] }),
  // You and Cy against Bo and Di.
  giant: (from) => ({
    format: 'commander',
    teams: [0, 1, 0, 1],
    house_rules: { teams: { mode: 'two_headed_giant', seats: [0, 1, 0, 1] } },
    seats: precon(from, 4),
  }),
  // You and Bo against a boss of the Warrens, as a fight of a Delve sets it up; its phases come early enough to be seen.
  boss: (from) => ({
    format: 'commander',
    teams: [0, 0, 1],
    names: ['Ana', 'Bo', 'Vex'],
    house_rules: { teams: { mode: 'shared_turns', seats: [0, 0, 1] } },
    seats: [
      ...precon(from, 2),
      {
        ...deck({ list: 'fdc-wretched-ranks' }),
        life: 55,
        boss: {
          innate: 'vex_bonecalling_ii',
          modifier: 'overflowing_mana',
          phases: [
            ['vex_grave_tide', 4],
            ['vex_bone_storm', 8],
          ],
        },
      },
    ],
  }),
}

/** The height of a screen by its width: two laptops, a phone upright and on its side, a tablet upright and on its side. */
export const HEIGHTS = { 1400: 900, 1280: 720, 390: 844, 844: 390, 820: 1180, 1180: 820 }

/** A screen that is touched; the others have a mouse. */
export const touched = (size) => size < 1200

/** Six Commander games, then each kind of evening at each size: the kind, the size, the seed and whose deck is first. */
export const GAMES = [
  ...[1400, 1400, 1400, 1280, 390, 390].map((size, index) => ({
    id: `game-${index + 1}`,
    kind: 'commander',
    size,
    seed: 7401 + index,
    from: index,
  })),
  ...['commander', 'duel', 'giant', 'boss'].flatMap((kind, at) =>
    [1400, 390, 844].map((size, index) => ({
      id: `${kind}-${size}`,
      kind,
      size,
      seed: 7501 + 10 * at + index,
      from: index,
    })),
  ),
]

/** The games only `hand.mjs` seats: built decks, and a tablet. */
export const BY_HAND = [
  ...[1400, 390, 820].map((size, from) => ({
    id: `built-${size}`,
    kind: 'built',
    size,
    seed: 7601 + from,
    from,
  })),
  { id: 'commander-1180', kind: 'commander', size: 1180, seed: 7611, from: 3 },
  { id: 'giant-820', kind: 'giant', size: 820, seed: 7612, from: 4 },
]

/** Who sits where; the first is the person. */
export const NAMES = ['Ana', 'Bo', 'Cy', 'Di']

/** The seats across from the person: everybody else, or the other team. */
export const foesOf = ({ teams, seats }) =>
  seats.map((_, seat) => seat).filter((seat) => (teams === undefined ? seat !== 0 : teams[seat] !== teams[0]))

/** The body of `POST /table` before the records are added: you and bots at the server's own level. */
export const tableOf = (game) => {
  const { teams: _, names = NAMES, seats, ...table } = KINDS[game.kind](game.from)
  return {
    ...table,
    seed: game.seed,
    opening: true,
    shuffled: true,
    seats: seats.map((one, index) => ({
      name: names[index],
      ...one,
      ...(index === 0 ? {} : { bot: 'normal' }),
    })),
  }
}
