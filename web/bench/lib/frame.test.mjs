// Goal: a bench reads a frame as the page does: objects alike are written out in batches and snapshots, and every other message is what was sent.
import { expect, test } from 'vitest'
import { wholeObjects } from '../../src/net/alike.ts'
import { readFrame } from './frame.mjs'

const goblin = { id: 4, name: 'Goblin', zone: 'Battlefield' }
const sent = [goblin, { id: 5, like: 4 }, { id: 7, name: 'Elf', zone: 'Battlefield' }, { id: 9, like: 5 }]

test.each([
  ['a batch', { type: 'Events', from_seq: 1, objects: sent }, (read) => read.objects],
  [
    'a snapshot',
    { type: 'Snapshot', seq: 1, state: { viewer: 0, objects: sent } },
    (read) => read.state.objects,
  ],
])('%s has every object whole', (_name, message, objects) => {
  const read = readFrame(JSON.stringify(message))
  expect(objects(read)).toEqual(wholeObjects(sent))
  expect(objects(read)[3]).toEqual({ ...goblin, id: 9 })
})

test('any other message is read as it is', () => {
  const message = { type: 'Decision', decision: { objects: 'none' } }
  expect(readFrame(JSON.stringify(message))).toEqual(message)
})
