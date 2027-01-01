// Goal: the unsaved changes of a deck come back from the browser as they were left, whatever lines they have, one that cannot be read is none, and only the newest decks keep theirs.
import { describe, expect, it, vi } from 'vitest'
import { cardHit } from '@/features/decks/fakeDecks'
import type { Draft } from './deckEdit'
import { dropKept, KEPT_DRAFTS, keepDraft, keptDecks, readKept } from './keptDraft'

const card = cardHit('Lightning Bolt')
const draft = (over: Partial<Draft> = {}): Draft => ({
  name: 'Burn',
  format: 'modern',
  notes: '',
  lines: [{ zone: 'main', card, count: 4, printingId: null }],
  ...over,
})

describe('kept drafts', () => {
  it.each<[string, Partial<Draft>]>([
    ['cards', {}],
    ['no cards and an empty name', { name: '', lines: [] }],
    [
      'an art and a card played by hand',
      { lines: [{ zone: 'sideboard', card, count: 1, printingId: 'p1', byHand: true }] },
    ],
  ])('bring back %s', (_name, over) => {
    expect(keepDraft('d1', draft(over))).toBe(true)
    expect(readKept('d1')).toEqual(draft(over))
    expect(readKept('d2')).toBeNull()
    dropKept('d1')
    expect(readKept('d1')).toBeNull()
  })

  it.each([
    ['no JSON', '{'],
    ['another shape', '[]'],
    [
      'a line of no zone',
      JSON.stringify({ ...draft(), lines: [{ zone: 'moon', card, count: 1, printingId: null }] }),
    ],
    [
      'a line without copies',
      JSON.stringify({ ...draft(), lines: [{ zone: 'main', card, count: 0, printingId: null }] }),
    ],
  ])('are none when they hold %s', (_name, text) => {
    localStorage.setItem('magic.deckDraft.d1', text)
    expect(readKept('d1')).toBeNull()
  })

  it('let the one changed longest ago go', () => {
    for (let at = 0; at <= KEPT_DRAFTS; at += 1) keepDraft(`d${at}`, draft(), at)
    expect(keptDecks().size).toBe(KEPT_DRAFTS)
    expect(readKept('d0')).toBeNull()
    expect(readKept('d1')).not.toBeNull()
  })

  it('say when the browser has no room', () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('full')
    })
    expect(keepDraft('d1', draft())).toBe(false)
  })
})
