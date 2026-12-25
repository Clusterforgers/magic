//! Goal: the server's list of lines and the page's own come together without a line lost, doubled or read twice.
import { describe, expect, it } from 'vitest'
import { chatLine, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { CHAT_LIMIT, isOwnLine, lineOf, mergeRoom, sameWho } from './talk'

const wire = Array.from({ length: 6 }, (_, n) => chatLine(n % 2, `line ${n}`))
const held = wire.map(lineOf)

describe('mergeRoom', () => {
  it.each([
    ['a page that joins', [], [0, 1, 2], [0, 1, 2]],
    ['a page that missed two', [0, 1], [0, 1, 2, 3], [0, 1, 2, 3]],
    ['a page that holds older ones', [0, 1, 2], [2, 3], [0, 1, 2, 3]],
    ['a page that missed more than is kept', [0], [3, 4], [0, 3, 4]],
    ['a server that knows none', [0, 1], [], [0, 1]],
  ])('%s', (_name, before, sent, after) => {
    const chat = before.map((n) => held[n]!)
    const merged = mergeRoom(
      chat,
      sent.map((n) => wire[n]!),
    )
    expect(merged.map((line) => line.text)).toEqual(after.map((n) => `line ${n}`))
    for (const line of chat) expect(merged).toContain(line)
  })

  it('keeps the lines the table itself said, and the newest of too many', () => {
    const own = { from: 0, text: 'drew a deck', table: true as const }
    expect(mergeRoom([own], [wire[0]!])[0]).toBe(own)
    const many = Array.from({ length: CHAT_LIMIT + 5 }, (_, n) => chatLine(0, String(n)))
    expect(mergeRoom([], many)).toHaveLength(CHAT_LIMIT)
  })
})

describe('whose line', () => {
  it.each([
    [seatedPerson(0), { seat: 0, watcher: null }, true],
    [seatedPerson(1), { seat: 0, watcher: null }, false],
    // A watcher's page sits past the last seat, a number that is nobody's in the chat.
    [watchingPerson(2, 'Mira'), { seat: 2, watcher: 1 }, false],
    [watchingPerson(1, 'Mira'), { seat: 2, watcher: 1 }, true],
    [{ who: 'Gone' as const, name: 'Bo' }, { seat: 2, watcher: null }, false],
  ])('%o read by %o', (by, self, own) => {
    expect(isOwnLine(lineOf(chatLine(2, 'x', by)), self)).toBe(own)
  })

  it('nobody is the same as somebody who left, not even another who left', () => {
    expect(sameWho('Gone', 'Gone')).toBe(false)
  })
})
