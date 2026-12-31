// Goal: a quick game's request seats the deck with its creator and bots or open seats after it, in the deck's format, and the choices survive a reload but never a damaged store.
import { describe, expect, it } from 'vitest'
import type { DeckInfo } from '@/net/api'
import {
  ANY_PRECON,
  FIRST_CHOICE,
  loadChoice,
  loadLastDeck,
  quickRequest,
  saveChoice,
  saveLastDeck,
} from './quickPlay'
import type { QuickChoice } from './quickPlay'

const BUILT_IN = [
  { id: 'green', name: 'Green' },
  { id: 'red', name: 'Red' },
] as DeckInfo[]
const PRECONS = ['precon:a', 'precon:b', 'precon:c']

const choice = (change: Partial<QuickChoice>): QuickChoice => ({ ...FIRST_CHOICE, ...change })
const request = (change: Partial<QuickChoice>, format: string) =>
  quickRequest(
    choice(change),
    ' Ada ',
    { id: 'd1', name: 'Mine', format },
    BUILT_IN,
    format === 'commander' ? PRECONS : [],
  )

describe('quickRequest', () => {
  it.each([2, 3, 4])('against bots fills all of %i seats, unlisted, whatever the format', (players) => {
    for (const format of ['commander', 'modern', 'freeform']) {
      const made = request({ players, level: 'hard' }, format)
      expect(made.format).toBe(format === 'commander' ? 'commander' : 'normal')
      expect(made.visibility).toBe('invite')
      expect(made.held).toBe(players)
      expect(made.seats).toHaveLength(players)
      expect(made.seats[0]).toEqual({ name: 'Ada', deck: 'd1' })
      for (const [at, seat] of made.seats.slice(1).entries()) {
        expect(seat).toMatchObject({ bot: true, level: 'hard' })
        if (format === 'commander') expect(seat.deck).toBe(PRECONS[at])
        else expect(BUILT_IN.map((deck) => deck.id)).toContain(seat.deck)
      }
    }
  })

  it.each([2, 3, 4])('with friends leaves the other seats of %i open and lists the game', (players) => {
    const made = request({ against: 'friends', players }, 'commander')
    expect(made).toMatchObject({ visibility: 'public', held: 1 })
    expect(made.seats).toHaveLength(players)
    expect(made.seats.slice(1).every((seat) => seat.bot === undefined && seat.deck === undefined)).toBe(true)
  })
})

describe('free new hands', () => {
  it.each(['bots', 'friends'] as const)('ask the server for as many as it allows, against %s', (against) => {
    for (const players of [2, 3, 4]) {
      expect(request({ against, players, freeHands: true }, 'commander').house_rules).toEqual({
        free_mulligans: 100,
      })
      expect(request({ against, players, freeHands: false }, 'modern')).not.toHaveProperty('house_rules')
    }
  })
})

describe('the remembered choice', () => {
  const store = (text: string | null) => {
    let kept = text
    return { getItem: () => kept, setItem: (_: string, value: string) => void (kept = value) }
  }

  it('comes back as it was kept', () => {
    const kept = store(null)
    const chosen = choice({ against: 'friends', players: 2, level: 'easy', freeHands: true })
    saveChoice(chosen, kept)
    expect(loadChoice(kept)).toEqual(chosen)
  })

  it.each([null, '', '{', '[]', '7', '{"players":99,"level":"god","against":3}'])(
    'is the first one for %j',
    (text) => {
      expect(loadChoice(store(text))).toEqual(FIRST_CHOICE)
    },
  )

  it.each([
    ['one kept before there were free new hands', '{"players":3,"level":"hard","against":"friends"}'],
    ['a damaged one', '{"players":3,"level":"hard","against":"friends","freeHands":"yes"}'],
  ])('has them off in %s', (_, text) => {
    expect(loadChoice(store(text))).toEqual({
      players: 3,
      level: 'hard',
      against: 'friends',
      freeHands: false,
    })
  })

  it('keeps the last deck, and none for a random one or a damaged store', () => {
    const kept = store(null)
    const deck = { id: 'd1', name: 'Elves', format: 'modern' }
    saveLastDeck(deck, kept)
    expect(loadLastDeck(kept)).toEqual(deck)
    saveLastDeck(ANY_PRECON, kept)
    expect(loadLastDeck(kept)).toBeNull()
    for (const text of [null, '{', '[]', '{"id":3}', '{"id":"","name":"","format":""}'])
      expect(loadLastDeck(store(text))).toBeNull()
  })
})
