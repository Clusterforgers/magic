/** Goal: a card of the hand on offer shows its number key and what the prompt says of it together; neither takes the other away, and a card with only one of them shows that one. */
import { describe, expect, it } from 'vitest'
import { handKeys, keyedNotes } from './handKeys'

describe('the notes on the cards of a hand', () => {
  const said = new Map([
    [12, { label: 'Drawn first', words: 'Drawn first' }],
    [99, { label: 'Targeted', words: 'Targeted' }],
  ])
  const keys = handKeys([11, 12, 13], new Set([11, 12]))

  it.each([
    [11, { key: '1', words: '' }],
    [12, { key: '2', label: 'Drawn first', words: 'Drawn first' }],
    [13, undefined],
    [99, { label: 'Targeted', words: 'Targeted' }],
  ])('say of card %i: %j', (id, note) => {
    expect(keyedNotes(keys, said).get(id)).toEqual(note)
  })
})
