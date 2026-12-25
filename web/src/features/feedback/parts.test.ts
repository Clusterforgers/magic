// Goal: the parts of feedback that need no page: every route has the right page and no address goes along, what is sent holds only the parts left in, texts are counted and cut by whole characters, and a draft survives in the browser, apart by account, whatever stands in the storage.
import { beforeEach, describe, expect, it } from 'vitest'
import { routeTree } from '@/routeTree.gen'
import { contextOf, partsOf } from './ContextChips'
import type { Known, Part } from './ContextChips'
import { EMPTY_DRAFT, keepDraft, readDraft } from './draft'
import { pageOf } from './pageOf'
import { charsOf, cutTo, PAGE_LABEL } from './words'

describe('the page of a route', () => {
  it.each([
    ['/', 'play'],
    ['/new', 'create'],
    ['/join/$code', 'lobby'],
    ['/game/$gameId', 'lobby'],
    ['/watch/$gameId', 'watching'],
    ['/replay/$gameId', 'replay'],
    ['/games', 'games'],
    ['/decks', 'decks'],
    ['/decks_/$deckId', 'builder'],
    ['/decks_/$deckId_/unvalidated', 'decks'],
    ['/decks_/unvalidated', 'decks'],
    ['/read_/bulk', 'review'],
    ['/stats_/$playerId_/vs/$otherId', 'stats'],
    ['/tournaments_/join/$code', 'tournaments'],
    ['/delves_/$delveId', 'delves'],
    ['/admin/games', 'account'],
    ['/feedback', 'account'],
    ['/dev/table', 'other'],
    ['__root__', 'other'],
    [undefined, 'other'],
  ])('%s is %s', (route, page) => {
    expect(pageOf(route)).toBe(page)
  })

  it('is known for every page a player can open', () => {
    const paths = Object.values(routeTree.children ?? {}).map((route) => route.options.id as string)
    expect(paths.length).toBeGreaterThan(20)
    for (const path of paths.filter((one) => !one.startsWith('/dev')))
      expect(PAGE_LABEL[pageOf(path)], path).not.toBe(PAGE_LABEL.other)
  })
})

const KNOWN: Known = {
  page: 'table',
  width: 1400.4,
  height: 900,
  table: { page: 'table', game: 'g1', turn: 5, round: 3, step: 'DeclareBlockers' },
}

describe('what goes along', () => {
  it('is all of it, in words and in the body', () => {
    expect(partsOf({ ...KNOWN, width: 1400 }, new Set()).map(({ label }) => label)).toEqual([
      'Table',
      'Round 3, Declare blockers',
      '1400 × 900',
      'App version',
    ])
    expect(contextOf(KNOWN, new Set())).toEqual({
      page: 'table',
      version: true,
      width: 1400,
      height: 900,
      game: 'g1',
      turn: 5,
      step: 'DeclareBlockers',
    })
  })

  it.each<[Part, string[]]>([
    ['page', ['page']],
    ['version', ['version']],
    ['window', ['width', 'height']],
    ['game', ['game', 'turn', 'step']],
  ])('is without %s once it is taken out', (part, keys) => {
    const all = contextOf(KNOWN, new Set())
    const context = contextOf(KNOWN, new Set([part]))
    for (const key of Object.keys(all) as Array<keyof typeof all>)
      if (keys.includes(key)) expect(context[key] || null, key).toBeNull()
      else expect(context[key], key).toEqual(all[key])
    expect(partsOf(KNOWN, new Set([part])).map((one) => one.part)).not.toContain(part)
  })

  it('fits the numbers of the wire', () => {
    expect(contextOf({ ...KNOWN, width: 1e9, height: -3 }, new Set())).toMatchObject({
      width: 65_535,
      height: 0,
    })
  })
})

describe('the length of a text', () => {
  it('counts whole characters and never cuts one', () => {
    const smile = '😀'
    expect(charsOf(smile.repeat(200))).toBe(200)
    expect(cutTo(smile.repeat(201), 200)).toBe(smile.repeat(200))
    expect(cutTo('short', 200)).toBe('short')
  })
})

describe('a draft', () => {
  beforeEach(() => localStorage.clear())
  const draft = { ...EMPTY_DRAFT, choice: 'hard' as const, first: 'Undo', second: 'hidden' }

  it('is kept for its account alone', () => {
    keepDraft('ada', draft)
    expect(readDraft('ada')).toEqual(draft)
    expect(readDraft('bo')).toEqual(EMPTY_DRAFT)
  })

  it('without words is forgotten', () => {
    keepDraft('ada', draft)
    keepDraft('ada', { ...EMPTY_DRAFT, choice: 'idea', first: '  ' })
    expect(localStorage).toHaveLength(0)
  })

  it.each(['', 'nonsense', '[]', '7', '{"choice":"evil","first":3,"card":{"name":1}}'])(
    'that reads "%s" is empty',
    (kept) => {
      localStorage.setItem('magic.feedback.ada', kept)
      expect(readDraft('ada')).toEqual(EMPTY_DRAFT)
    },
  )
})
