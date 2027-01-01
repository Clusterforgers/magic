// Goal: the cards still in a player's hand when the last game with a deck ended stand above it in the builder, lands and other decks' games aside, and each leaves the deck in one press until the list is put away.
import { screen, within } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import {
  heldCards,
  heldWith,
  noteHeld,
  noteHeldAtEnd,
  notePlayedDeck,
  watchHeld,
} from '@/features/again/playedDeck'
import { createPlayStore } from '@/play/store'
import { clone } from '@/test-utils/batches'
import { lateJoin } from '@/test-utils/transcripts'
import { copies, renderBuilder } from './renderBuilder'

afterEach(() => window.sessionStorage.clear())

const ended = (deck: string, held: string[]): void => {
  notePlayedDeck('g1', { id: deck, name: 'Burn' })
  noteHeld('g1', held)
}
const list = () => screen.queryByRole('region', { name: 'Still in your hand when your last game ended' })

describe('the cards that did nothing', () => {
  it('stand once each above the deck and leave it in one press', async () => {
    ended('deck-1', ['Lightning Bolt', 'Lightning Bolt', 'Duress', 'Not In The Deck'])
    const { user } = await renderBuilder()
    const region = list()
    if (region === null) throw new Error('no list')
    // Duress is in the sideboard, which no game draws from.
    expect(within(region).getAllByRole('listitem')).toHaveLength(1)
    await user.click(within(region).getByRole('button', { name: 'Take out Lightning Bolt' }))
    expect(copies('Lightning Bolt')).toBe(3)
    await user.click(within(region).getByRole('button', { name: 'Done' }))
    expect(list()).toBeNull()
    expect(heldWith('deck-1')).toEqual([])
  })

  it.each([
    ['after a game with another deck', 'deck-2', ['Lightning Bolt']],
    ['after an empty hand', 'deck-1', []],
  ])('are not told %s', async (_name, deck, held) => {
    ended(deck, held)
    await renderBuilder()
    expect(list()).toBeNull()
  })

  it('are read from the hand of the player’s own seat, lands aside', () => {
    const view = clone(lateJoin.expected)
    const [player] = view.players
    const [first, second] = view.objects
    if (player === undefined || first === undefined || second === undefined)
      throw new Error('an empty fixture')
    first.types = ['Land']
    second.types = ['Creature']
    player.hand = { count: 2, cards: [first.id, second.id] }
    expect(heldCards(view, player.seat)).toEqual([second.name])
    expect(heldCards(view, 99)).toEqual([])
  })

  it.each([
    ['gives up, and their cards leave the game', 'Conceded', true],
    ['is beaten, and their cards leave the game', 'ZeroLife', true],
    ['goes out with the hand still in sight', 'Conceded', false],
  ] as const)('are noted when a player %s while the others play on', (_name, lost, cardsLeave) => {
    const view = clone(lateJoin.expected)
    const [player] = view.players
    const [card] = view.objects
    if (player === undefined || card === undefined) throw new Error('an empty fixture')
    card.types = ['Creature']
    player.hand = { count: 1, cards: [card.id] }
    notePlayedDeck('g1', { id: 'deck-1', name: 'Burn' })
    const store = createPlayStore()
    const stop = watchHeld('g1', store)
    store.setState({ seat: player.seat, view })
    expect(heldWith('deck-1')).toEqual([])
    const out = clone(view)
    const gone = out.players[0]
    if (gone === undefined) throw new Error('an empty fixture')
    gone.lost = lost
    if (cardsLeave) gone.hand = { count: 0, cards: [] }
    store.setState({ view: out })
    expect(heldWith('deck-1')).toEqual([card.name])
    // The end of the others' game finds an empty hand and leaves the note alone.
    const end = clone(out)
    store.setState({ view: end })
    noteHeldAtEnd('g1', end, player.seat)
    expect(heldWith('deck-1')).toEqual([card.name])
    stop()
  })

  it('belong to the game that ended', () => {
    notePlayedDeck('g1', { id: 'deck-1', name: 'Burn' })
    noteHeld('g0', ['Lightning Bolt'])
    expect(heldWith('deck-1')).toEqual([])
  })
})
