// Goal: the lobby of a game made to start at once presses Ready for its creator, once, only when the seat has a deck, and any other lobby waits for the player.
import { afterEach, describe, expect, it } from 'vitest'
import { arrived, startOnArrival } from '@/lib/startOnArrival'
import { jsonResponse } from '@/test-utils/fakeFetch'
import { GAME_ID, renderGame } from '@/test-utils/gameHarness'
import { lobbyMessage, SEAT_DECK } from '@/test-utils/lobbyFrames'

afterEach(() => arrived(GAME_ID))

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
  return h.socket().sentTypes.filter((type) => type === 'Ready').length
}

describe('starting on arrival', () => {
  it.each([
    ['a game made to start', true, SEAT_DECK, 1],
    ['a game made to start whose seat has no deck', true, null, 0],
    ['any other game', false, SEAT_DECK, 0],
  ])('%s', async (_, starts, deck, presses) => {
    if (starts) startOnArrival(GAME_ID)
    expect(await lobby(deck)).toBe(presses)
  })
})
