/** The precons of an evening, read from the lists of the Delves content, and the six tables they make. */
import { readFileSync } from 'node:fs'
import path from 'node:path'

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

/** The six games: the person's deck, the three after it across, the size of the screen and the seed. */
export const GAMES = [1400, 1400, 1400, 1280, 390, 390].map((width, index) => ({
  id: `game-${index + 1}`,
  size: width,
  seed: 7401 + index,
  decks: [0, 1, 2, 3].map((place) => DECKS[(index + place) % DECKS.length]),
}))

/** Who sits where; the first is the person. */
export const NAMES = ['Ana', 'Bo', 'Cy', 'Di']

/** The body of `POST /table` before the records are added: you and three bots at the server's own level. */
export const tableOf = (game) => ({
  seed: game.seed,
  format: 'commander',
  opening: true,
  shuffled: true,
  seats: game.decks.map((one, index) => ({
    name: NAMES[index],
    ...deck(one),
    ...(index === 0 ? {} : { bot: 'normal' }),
  })),
})
