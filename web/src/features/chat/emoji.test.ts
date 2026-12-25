//! Goal: a name finds its emoji wherever it stands in a line, and what only looks like a name stays as written.
import { describe, expect, it } from 'vitest'
import { completed, typingAt } from './completion'
import { findEmoji, isOnlyEmoji, readBook, withEmoji } from './emoji'
import { EMOJI_GROUPS } from './emojiData'

const book = readBook(EMOJI_GROUPS)

describe('the list itself', () => {
  const all = book.groups.flatMap((group) => group.emoji)

  it('has a name and one emoji on every line, and no emoji or name twice', () => {
    for (const each of all) {
      expect(each.names[0], each.text).toMatch(/^[a-z0-9_+-]+$/)
      expect(each.text.startsWith('{') || isOnlyEmoji(each.text), each.names[0]).toBe(true)
    }
    expect(new Set(all.map((each) => each.text)).size).toBe(all.length)
    const names = all.flatMap((each) => each.names)
    expect(names.filter((name, at) => names.indexOf(name) !== at)).toEqual([])
  })
})

describe('withEmoji', () => {
  it.each([
    [':joy:', '😂'],
    ['well :joy: then', 'well 😂 then'],
    [':JOY:', '😂'],
    [':+1:', '👍'],
    [':thumbsup:', '👍'],
    [':w::u:', '{W}:u:'],
    ['pay :w: and :tap: it', 'pay {W} and {T} it'],
    [':nosuchname:', ':nosuchname:'],
    ['at 10:30:15', 'at 10:30:15'],
    ['a:joy:b', 'a:joy:b'],
    ['http://x:80:', 'http://x:80:'],
    [':D', ':D'],
  ])('%s becomes %s', (text, drawn) => {
    expect(withEmoji(book, text)).toBe(drawn)
  })
})

describe('typingAt', () => {
  it.each([
    [':jo', 'jo', 0],
    ['hi :sk', 'sk', 3],
    ['(:sk', 'sk', 1],
    [':j', null, 0],
    [':D', null, 0],
    ['10:30', null, 0],
    ['::jo', null, 0],
    [':jo y', null, 0],
    [':joy:', null, 0],
  ])('%o', (text, query, start) => {
    const found = typingAt(text, text.length)
    expect(found?.query ?? null).toBe(query)
    if (found !== null) expect(found.start).toBe(start)
  })

  it.each([
    ['at the end', 'hi :jo', 6, 'hi 😂 ', 5 + 1],
    ['in the middle', ':jo there', 3, '😂 there', 3],
    ['against a word', ':jothere', 3, '😂 there', 3],
  ])('puts the pick %s and the caret behind it', (_name, text, caret, after, to) => {
    expect(completed(text, caret, typingAt(text, caret)!.start, '😂')).toEqual({ text: after, caret: to })
  })
})

describe('findEmoji', () => {
  it.each([
    ['joy', '😂'],
    ['thumbsu', '👍'],
    ['white', '{W}'],
    ['tap', '{T}'],
    ['drag', '🐲'],
    ['lol', '🤣'],
  ])('%s finds %s first', (query, first) => {
    expect(findEmoji(book, query, 8)[0]?.text).toBe(first)
  })

  it('offers no more than asked and nothing for nonsense', () => {
    expect(findEmoji(book, 'he', 8)).toHaveLength(8)
    expect(findEmoji(book, 'qqqq', 8)).toEqual([])
  })
})

describe('isOnlyEmoji', () => {
  it.each([
    ['😂', true],
    ['😂 👍🏽', true],
    ['👨‍👩‍👧', true],
    ['🇩🇪', true],
    ['❤️', true],
    ['😂😂😂😂', false],
    ['😂 ok', false],
    ['1', false],
    ['#', false],
    ['', false],
  ])('%o is %s', (text, only) => {
    expect(isOnlyEmoji(text)).toBe(only)
  })
})
