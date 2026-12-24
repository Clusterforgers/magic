// Goal: the search of the Decks page finds a deck by any words of its name, commanders or format whatever their case, order or accents, and sorts without touching the list it was given.
import { describe, expect, it } from 'vitest'
import type { DeckListItem } from '@/protocol/generated'
import { findDecks } from './findDecks'

const deck = (name: string, format: string, ...commanders: string[]) =>
  ({
    id: name,
    name,
    format,
    commanders: commanders.map((card) => ({ name: card })),
  }) as unknown as DeckListItem
const DECKS = [
  deck('Zombies', 'commander', 'Lim-Dûl the Necromancer'),
  deck('Burn', 'modern'),
  deck('Atraxa counters', 'commander', 'Atraxa, Praetors’ Voice'),
]
const names = (list: DeckListItem[]) => list.map((entry) => entry.name)

describe('findDecks', () => {
  it.each([
    ['', ['Zombies', 'Burn', 'Atraxa counters']],
    ['BURN', ['Burn']],
    ['lim-dul', ['Zombies']],
    ['counters atraxa', ['Atraxa counters']],
    ['commander', ['Zombies', 'Atraxa counters']],
    ['burn commander', []],
  ])('%j finds %j', (query, found) => {
    expect(names(findDecks(DECKS, query, 'saved'))).toEqual(found)
  })

  it('sorts by name and leaves the list as it was', () => {
    expect(names(findDecks(DECKS, '', 'name'))).toEqual(['Atraxa counters', 'Burn', 'Zombies'])
    expect(DECKS[0]?.name).toBe('Zombies')
  })
})
