// Goal: the review screen's pure rules hold: each row state has one tone and the engine's words come from the writer or the differing wording, the counts read as a sentence, a wrong note is required and bounded, the address names one deck, a precon, the account's decks, every card or, with nothing, the share of the week, each with its heading, the next card skips the judged ones and wraps, an answer key is C, W or N outside a text field only, and the table offers a read for a card on a read or with clauses by hand.
import { describe, expect, it } from 'vitest'
import type { ReadRow } from '@/protocol/generated'
import { READ_CARDS, READ_QUEUE } from './dev/fixture'
import {
  MAX_READ_NOTE_CHARS,
  allInDecks,
  countLine,
  countsLine,
  engineWords,
  lookLine,
  nextToRead,
  noteProblem,
  queueKey,
  queueWords,
  toneOf,
  verdictKey,
} from './model'
import { readableOf } from './readable'
import { parseReadSearch, targetOf } from './search'

const ROW = Object.values(READ_CARDS)[0]!.sheet.rows[0]!
const withState = (state: ReadRow['state'], wording: string | null = null): ReadRow => ({
  ...ROW,
  state,
  wording,
})

const FIRST = Object.values(READ_CARDS)[0]!

describe('rows', () => {
  it.each([
    [withState('written', 'Flying'), 'written', 'Flying'],
    [withState('no_clause'), 'no_clause', null],
    [withState({ differs: { written: 'Surveil 1.' } }), 'differs', 'Surveil 1.'],
    [withState({ differs: { written: 'Surveil 1.' } }, 'Own words.'), 'differs', 'Own words.'],
    [withState({ differs: { written: '~ deals 1. Tap ~.' } }), 'differs', 'Opt deals 1. Tap Opt.'],
    [withState({ unwritten: { construct: 'x' } }), 'unwritten', null],
    [withState({ by_hand: { reason: null } }), 'by_hand', null],
  ])('reads a row as its tone and engine words', (row, tone, words) => {
    expect(toneOf(row)).toBe(tone)
    expect(engineWords(row, 'Opt')).toBe(words)
  })

  const differs = withState({ differs: { written: 'Surveil 1.' } })
  const unwritten = withState({ unwritten: { construct: 'x' } })
  it.each([
    [[withState('written')], null],
    [[withState('written'), differs], 'Read closely: 1 part is worded differently by the game.'],
    [[unwritten, unwritten], 'Read closely: 2 parts are not checked yet. That alone is no fault.'],
    [
      [differs, { ...differs, continues: true }, unwritten],
      'Read closely: 1 part is worded differently by the game, 1 part is not checked yet.',
    ],
  ])('says where a fault would be, a clause that goes on with another counted once', (rows, words) => {
    expect(lookLine({ ...FIRST, sheet: { ...FIRST.sheet, rows } })).toBe(words)
  })
})

describe('countsLine', () => {
  it.each([
    [{ correct: 0, wrong: 0, forge: false }, null],
    [{ correct: 0, wrong: 0, forge: true }, 'Translated from Forge; nobody has read it yet'],
    [{ correct: 1, wrong: 0, forge: false }, 'Found correct by 1 player'],
    [{ correct: 3, wrong: 2, forge: false }, 'Found correct by 3 players, found wrong 2 times'],
    [{ correct: 0, wrong: 1, forge: true }, 'Found wrong once'],
  ])('reads %j', (counts, line) => {
    expect(countsLine(counts)).toBe(line)
  })
})

describe('noteProblem', () => {
  it.each([
    ['', 'Say what the rules do wrong.'],
    ['   \n ', 'Say what the rules do wrong.'],
    ['it\tdraws', 'Remove the tab or control character.'],
    ['é'.repeat(MAX_READ_NOTE_CHARS + 1), `Keep the note to ${MAX_READ_NOTE_CHARS} characters.`],
  ])('refuses %j', (note, problem) => {
    expect(noteProblem(note)).toBe(problem)
  })

  it.each(['draws two', 'line one\nline two', 'é'.repeat(MAX_READ_NOTE_CHARS)])('takes %j', (note) => {
    expect(noteProblem(note)).toBeNull()
  })
})

describe('the address', () => {
  it.each([
    [{}, { share: true }],
    [{ all: true }, null],
    [{ all: '1' }, null],
    [{ all: 'true', mine: true }, { mine: true }],
    [{ deck: 'd1', all: true }, { deck: 'd1' }],
    [{ deck: ' d1 ' }, { deck: 'd1' }],
    [{ precon: 'c18' }, { precon: 'c18' }],
    [{ deck: 'd1', precon: 'c18' }, { deck: 'd1' }],
    [{ deck: '', precon: 'c18' }, { precon: 'c18' }],
    [{ deck: 3 }, { share: true }],
    [{ mine: true }, { mine: true }],
    [{ mine: 'true' }, { mine: true }],
    [{ mine: 1 }, { mine: true }],
    [{ mine: false }, { share: true }],
    [{ mine: 'yes' }, { share: true }],
    [{ deck: 'd1', mine: true }, { deck: 'd1' }],
  ])('reads %j', (search, target) => {
    expect(targetOf(parseReadSearch(search))).toEqual(target)
  })

  it.each([
    [null, 'all', 'Review every card', false],
    [{ mine: true } as const, 'mine', 'Review cards', true],
    [{ share: true } as const, 'share', 'Your cards this week', false],
    [{ deck: 'd1' }, 'deck:d1', 'Review Izzet', true],
    [{ precon: 'c18' }, 'precon:c18', 'Review Izzet', false],
  ])('keeps %j as %s under the heading %s', (target, key, heading, inDecks) => {
    expect(queueKey(target)).toBe(key)
    expect(queueWords(target, 'Izzet').heading).toBe(heading)
    expect(allInDecks(target)).toBe(inDecks)
  })

  it('counts the cards of the decks without naming how many are in a deck', () => {
    expect(countLine(READ_QUEUE.cards, new Set(), { mine: true })).toBe(`${READ_QUEUE.cards.length} to read.`)
    expect(countLine(READ_QUEUE.cards, new Set(), null)).toMatch(/of them in your decks\.$/)
  })
})

describe('nextToRead', () => {
  const cards = READ_QUEUE.cards
  const [a, b, c] = cards.map((card) => card.oracle_id) as [string, string, string]
  it.each([
    [new Set<string>(), null, a],
    [new Set([a]), a, b],
    [new Set([a, b]), b, c],
    [new Set([b, c]), c, a],
    [new Set([a, b, c]), b, null],
  ])('after %j at %s goes to %s', (done, current, next) => {
    expect(nextToRead(cards, done, current)).toBe(next)
  })
})

describe('verdictKey', () => {
  const key = (key: string, rest: Partial<KeyboardEvent> = {}, target: EventTarget | null = document.body) =>
    verdictKey({ key, ctrlKey: false, metaKey: false, altKey: false, target, ...rest })
  it('reads C, W and N in any case', () => {
    expect([key('c'), key('C'), key('w'), key('W'), key('n'), key('N'), key('x')]).toEqual([
      'correct',
      'correct',
      'wrong',
      'wrong',
      'unsure',
      'unsure',
      null,
    ])
  })
  it('ignores a key with a modifier or in a text field', () => {
    expect(key('c', { ctrlKey: true })).toBeNull()
    expect(key('w', { metaKey: true })).toBeNull()
    expect(key('c', {}, document.createElement('textarea'))).toBeNull()
    expect(key('c', {}, document.createElement('input'))).toBeNull()
  })
})

describe('readableOf', () => {
  const object = { name: 'Opt', identity: { oracle_id: 'o1' } }
  it.each([
    [{ ...object, read: true }, 0, { oracleId: 'o1', name: 'Opt' }],
    [{ ...object }, 2, { oracleId: 'o1', name: 'Opt' }],
    [{ ...object }, 0, null],
    [{ name: 'Opt', read: true }, 1, null],
  ])('offers %j with %i clauses by hand', (card, byHand, reading) => {
    expect(readableOf(card, byHand)).toEqual(reading)
  })
})
