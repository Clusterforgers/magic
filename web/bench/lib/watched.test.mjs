// Goal: a key is one step of a flow, and what a watcher gets of a seat's messages holds no hand, no question and no seat, whatever the message.
import { expect, test } from 'vitest'
import { stepOf } from './play.mjs'
import { watched } from './table.mjs'

const view = {
  viewer: 0,
  players: [
    { seat: 0, hand: { count: 1, cards: [4] } },
    { seat: 1, hand: { count: 2, cards: null } },
  ],
}
const objects = [
  { id: 4, zone: 'Hand', name: 'Forest' },
  { id: 5, zone: 'Battlefield', name: 'Hill Giant' },
]

test.each([
  [
    'Snapshot',
    { type: 'Snapshot', seq: 1, state: { ...view, objects } },
    (told) => [told.state, told.state.objects],
  ],
  [
    'Events',
    { type: 'Events', from_seq: 1, events: [], table: view, objects, gone: [] },
    (told) => [told.table, told.objects],
  ],
])('%s shows the table without the hand', (_, message, read) => {
  const [table, seen] = read(watched(message, 2))
  expect(table).toMatchObject({ viewer: 2, spectator: true })
  expect(table.players.map((player) => player.hand)).toEqual([
    { count: 1, cards: null },
    { count: 2, cards: null },
  ])
  expect(seen.map((object) => object.id)).toEqual([5])
})

test.each(['Decision', 'Stops', 'TakeBackOffer', 'Yielding'])('%s is the seat’s own', (type) => {
  expect(watched({ type }, 2)).toBeNull()
})

test('a key is a step of its own', () => {
  expect(stepOf('key Enter')).toEqual({ target: 'key Enter', key: 'Enter' })
})
