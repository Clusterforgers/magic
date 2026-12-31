/** Goal: every target that would leave a later one nothing to take is named once with what is missing, few or many of them, one reason or several; and its card on the table carries the reason, while a player and a card with a note of its own keep theirs. */
import { describe, expect, it } from 'vitest'
import type { BarredTarget, Target } from '@/protocol/generated'
import { barredTargetWords, withBarredNotes } from './barredTargets'

const object = (id: number): Target => ({ Object: { id, counter: 0 } })
const CREATURE = 'other target creature that player controls'
const barred = (ids: readonly number[], wants = CREATURE): BarredTarget[] =>
  ids.map((id) => ({ target: object(id), wants }))
const nameOf = (target: Target): string =>
  'Player' in target ? `Seat ${target.Player}` : `Card ${target.Object.id}`

describe('barredTargetWords', () => {
  it.each([
    [[], ''],
    [barred([1]), `Not now: Card 1. No ${CREATURE}.`],
    [barred([1, 2]), `Not now: Card 1 and Card 2. No ${CREATURE}.`],
    [barred([1, 1]), `Not now: Card 1. No ${CREATURE}.`],
    [barred([1, 2, 3]), `Not now: Card 1, Card 2 and Card 3. No ${CREATURE}.`],
    [barred([1, 2, 3, 4]), `Not now: Card 1, Card 2, Card 3 and 1 other. No ${CREATURE}.`],
    [
      barred(Array.from({ length: 100 }, (_, id) => id)),
      `Not now: Card 0, Card 1, Card 2 and 97 others. No ${CREATURE}.`,
    ],
    [
      [...barred([1]), { target: { Player: 2 }, wants: 'up to one target land' }],
      `Not now: Card 1. No ${CREATURE}. Not now: Seat 2. No target land.`,
    ],
    [
      barred([1], 'another target creature with the same controller'),
      'Not now: Card 1. No other target creature with the same controller.',
    ],
  ])('%j', (given, words) => {
    expect(barredTargetWords(given, nameOf)).toBe(words)
  })
})

describe('withBarredNotes', () => {
  it('writes the reason on each barred card and leaves the other notes', () => {
    const paid = new Map([[9, { words: 'Pays the cost' }]])
    const notes = withBarredNotes(paid, [...barred([1, 2]), { target: { Player: 1 }, wants: CREATURE }])
    expect([...notes.keys()]).toEqual([9, 1, 2])
    expect(notes.get(1)).toMatchObject({ hint: `No ${CREATURE}`, line: `No ${CREATURE}.`, blocked: {} })
    expect(notes.get(9)).toEqual({ words: 'Pays the cost' })
    expect(withBarredNotes(paid, [])).toBe(paid)
  })
})
