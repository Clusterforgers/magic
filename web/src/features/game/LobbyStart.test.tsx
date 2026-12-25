// Goal: the lobby of a game made to start at once presses Ready for its creator, once, only when the seat has a deck, and any other lobby waits for the player; the switch that hides the hand from spectators stands once in the lobby, wide or narrow.
import { fireEvent, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { arrived, startOnArrival } from '@/lib/startOnArrival'
import { jsonResponse } from '@/test-utils/fakeFetch'
import { GAME_ID, renderGame } from '@/test-utils/gameHarness'
import { lobbyMessage, SEAT_DECK } from '@/test-utils/lobbyFrames'

afterEach(() => {
  arrived(GAME_ID)
  vi.unstubAllGlobals()
})

async function lobby(deck: typeof SEAT_DECK | null) {
  const h = await renderGame({
    script: {
      game: () =>
        jsonResponse(200, {
          started: false,
          seats: [
            { seat: 0, name: 'Ann' },
            { seat: 1, name: 'Bot' },
          ],
          connected: [0, 1],
          ready: [1],
          result: null,
          visibility: 'invite',
        }),
    },
  })
  h.join(0, 2)
  const send = async () => {
    h.deliver(
      lobbyMessage([
        ['Ann', true, false, deck],
        ['Bot', true, true, SEAT_DECK],
      ]),
    )
    await h.settle()
  }
  await send()
  await send()
  return h
}

describe('starting on arrival', () => {
  it.each([
    ['a game made to start, without showing its lobby', true, SEAT_DECK, 1, false],
    ['a game made to start whose seat has no deck', true, null, 0, true],
    ['any other game', false, SEAT_DECK, 0, true],
  ])('%s', async (_, starts, deck, presses, shown) => {
    if (starts) startOnArrival(GAME_ID)
    const h = await lobby(deck)
    expect(h.socket().sentTypes.filter((type) => type === 'Ready')).toHaveLength(presses)
    expect(document.querySelector('[data-slot="lobby-status"]') !== null).toBe(shown)
    expect(document.querySelector('[data-slot="game-starting"]') !== null).toBe(!shown)
  })
})

describe('a hand kept from spectators', () => {
  it.each([
    ['wide', true],
    ['narrow', false],
  ])('is switched once in a %s lobby, before the game starts', async (_, matches) => {
    vi.stubGlobal('matchMedia', () => ({ matches, addEventListener: vi.fn(), removeEventListener: vi.fn() }))
    const h = await lobby(SEAT_DECK)
    const toggle = screen.getByRole('switch', { name: 'Spectators see my hand' })
    expect(toggle).toBeChecked()
    fireEvent.click(toggle)
    expect(h.socket().sent.at(-1)).toEqual({ type: 'HideHand', on: true })
    h.deliver({ type: 'HandHidden', on: true })
    expect(toggle).not.toBeChecked()
  })
})
