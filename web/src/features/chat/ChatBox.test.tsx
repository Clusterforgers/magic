//! Goal: a line says who said it and whether they play, a refusal is told in the box, and the list follows only a reader at its end.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ChatRefusal } from '@/protocol/generated'
import { lineOf } from '@/play/talk'
import type { ChatLine } from '@/play/talk'
import { chatLine, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { renderTable } from '@/test-utils/tableHarness'
import { ChatBox } from './ChatBox'
import { REFUSAL_MS } from './Composer'

const list = () => screen.getByRole('log', { name: 'Chat' })
const input = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Message to the table' })
const line = (...args: Parameters<typeof chatLine>): ChatLine => lineOf(chatLine(...args))

afterEach(() => vi.useRealTimers())

describe('who said a line', () => {
  const cases: [string, ChatLine, number | null, string][] = [
    ['another player', line(1, 'hi', seatedPerson(1, 'Bo')), null, 'Bo: hi'],
    ['this seat', line(0, 'hi', seatedPerson(0, 'Ada')), null, 'You: hi'],
    ['a watcher', line(2, 'hi', watchingPerson(0, 'Mira')), null, 'Mira (watching): hi'],
    [
      'a watcher who sees hands',
      line(2, 'hi', watchingPerson(0, 'Mira', true)),
      null,
      'Mira (watching, sees hands): hi',
    ],
    ['a watcher named like a player', line(2, 'hi', watchingPerson(0, 'Bo')), null, 'Bo (watching): hi'],
    ['this watcher', line(2, 'hi', watchingPerson(3, 'Mira')), 3, 'You (watching): hi'],
    ['another watcher', line(2, 'hi', watchingPerson(4, 'Tom')), 3, 'Tom (watching): hi'],
    ['a player who gave the seat up', line(1, 'hi', { who: 'Gone', name: 'Old Bo' }), null, 'Old Bo: hi'],
    ['a line an older server sent', { from: 1, text: 'hi' }, null, 'Bo: hi'],
  ]
  it.each(cases)('%s', (_name, said, chatSelf, words) => {
    renderTable({ seats: 2, ui: <ChatBox />, state: (state) => ({ ...state, chat: [said], chatSelf }) })
    expect(list().textContent).toBe(words)
  })

  it.each(['<b>bold</b>', '&lt;', '\u202Eright to left', 'https://example.org'])(
    'draws %o as plain text',
    (text) => {
      renderTable({ seats: 2, ui: <ChatBox />, state: (state) => ({ ...state, chat: [line(1, text)] }) })
      expect(list().querySelector('bdi')?.textContent).toBe(text)
      expect(list().querySelector('b, a')).toBeNull()
    },
  )
})

describe('a refused line', () => {
  const refusals: [ChatRefusal, RegExp][] = [
    [{ TooManyLines: { wait_ms: 1 } }, /again in 1 second\./],
    [{ TooManyLines: { wait_ms: 2100 } }, /again in 3 seconds\./],
    ['TooLong', /500 characters at most/],
  ]
  it.each(refusals)('%o is told above the box for a while', (reason, words) => {
    vi.useFakeTimers()
    const { update } = renderTable({ seats: 2, ui: <ChatBox /> })
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
    update(() => ({ chatRefused: { reason, at: 1 } }))
    expect(screen.getByRole('status')).toHaveTextContent(words)
    act(() => void vi.advanceTimersByTime(REFUSAL_MS))
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
    update(() => ({ chatRefused: { reason, at: 2 } }))
    expect(screen.getByRole('status')).toHaveTextContent(words)
  })

  it.each([
    ['an empty box gets the line back', '', 'first'],
    ['a line begun since stays', 'second', 'second'],
  ])('%s', async (_name, typed, left) => {
    const { user, update } = renderTable({ seats: 2, ui: <ChatBox />, session: { chat: () => true } })
    await user.type(input(), 'first{Enter}')
    if (typed !== '') await user.type(input(), typed)
    update(() => ({ chatRefused: { reason: { TooManyLines: { wait_ms: 900 } }, at: 1 } }))
    expect(input()).toHaveValue(left)
  })
})

describe('following the newest line', () => {
  /** A list 100 px high over 1000 px of lines, scrolled to `top`. */
  function scrolledTo(top: number): HTMLElement {
    const element = list()
    Object.defineProperty(element, 'scrollHeight', { value: 1000, configurable: true })
    Object.defineProperty(element, 'clientHeight', { value: 100, configurable: true })
    element.scrollTop = top
    fireEvent.scroll(element)
    return element
  }

  it.each([
    ['at the end', 900, 1, 1000],
    ['almost at the end', 860, 1, 1000],
    ['scrolled back', 300, 1, 300],
    ['scrolled back, but the line is their own', 300, 0, 1000],
  ])('a reader %s', (_name, top, from, after) => {
    const { update } = renderTable({ seats: 2, ui: <ChatBox /> })
    const element = scrolledTo(top)
    update((state) => ({ chat: [...state.chat, line(from, 'new')] }))
    expect(element.scrollTop).toBe(after)
  })
})
