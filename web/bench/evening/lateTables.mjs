/** The tables of a long game: four seats with thirty permanents and more each, dealt from the decks of an evening. */
import { KINDS } from './decks.mjs'
import { record, spread } from '../lib/table.mjs'

/** How many lands and how many other permanents stand on a board. */
const LANDS = 11
const OTHERS = 22
const HAND = 5

const NAMES = ['Ana', 'Bo', 'Cyra', 'Dov']

/** The same order of `cards` for the same `seed`. */
function dealt(cards, seed) {
  let state = seed * 7919 + 13
  const next = () => {
    state = (state * 48_271) % 2_147_483_647
    return state
  }
  return cards
    .map((card) => ({ card, at: next() }))
    .toSorted((a, b) => a.at - b.at)
    .map(({ card }) => card)
}

/** The seat of `deck` late in a game: its board, a hand, a graveyard and the rest of the library. */
function seat({ commanders, library }, name, seed) {
  const cards = dealt(spread(library), seed)
  const typeOf = new Map(cards.map((card) => [card, record(card).type_line ?? '']))
  const lands = cards.filter((card) => typeOf.get(card).includes('Land')).slice(0, LANDS)
  const stays = /Creature|Artifact|Enchantment|Planeswalker/u
  const others = cards
    .filter((card) => stays.test(typeOf.get(card)) && !/Land|Aura/u.test(typeOf.get(card)))
    .slice(0, OTHERS)
  const rest = [...cards]
  for (const card of [...lands, ...others]) rest.splice(rest.indexOf(card), 1)
  return {
    name,
    // Enough life that the turns measured are not the last ones.
    life: 120,
    commanders,
    battlefield: [...lands, ...others],
    hand: rest.slice(0, HAND),
    graveyard: rest.slice(HAND, HAND + 8),
    library: rest.slice(HAND + 8),
  }
}

/** The games that are counted: which decks, from which one on. */
export const LATE = [
  { id: 'precons', kind: 'commander', from: 0 },
  { id: 'others', kind: 'commander', from: 4 },
  { id: 'built', kind: 'built', from: 0 },
  { id: 'copies', kind: 'built', from: 2 },
  { id: 'tokens', kind: 'tokens', from: 0 },
]

/** The table of one of `LATE`, as `lib/table.mjs` takes it: the person first, three bots after. */
export function lateTable({ kind, from }) {
  const made = KINDS[kind](from)
  return {
    format: made.format,
    seed: 11 + from,
    at: [37, 0, 'Main1'],
    seats: made.seats.map((deck, place) => ({
      ...seat(deck, NAMES[place], from * 10 + place + 1),
      ...(place === 0 ? {} : { bot: 'normal' }),
    })),
  }
}
