//! Goal: a call is written from a list of who is here, stands out for the one it names alone, sounds once, sits in the title while the page is behind others, and is over once the chat is in sight.
import { act, renderHook, screen, within } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createPlayStore } from '@/play/store'
import { callsSelf, lineOf, missedCall } from '@/play/talk'
import type { ChatPerson } from '@/protocol/generated'
import { setSoundsOn } from '@/features/sound/soundPrefs'
import { chatLine, listed, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { renderTable } from '@/test-utils/tableHarness'
import { ChatBox } from './ChatBox'
import { findPeople, typingAt } from './completion'
import { useCallNotice } from './useCallNotice'

const input = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Message to the table' })
const WATCHERS = [watchingPerson(0, 'Mira'), watchingPerson(1, 'Bo'), watchingPerson(2, 'Bo')]

/** A line that calls `calls`. */
const calling = (text: string, ...calls: ChatPerson[]) =>
  lineOf({ ...chatLine(1, text, seatedPerson(1, 'Bo')), calls })

function hide(hidden: boolean): void {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(hidden ? 'hidden' : 'visible')
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(hidden)
  act(() => void document.dispatchEvent(new Event('visibilitychange')))
}

afterEach(() => {
  vi.restoreAllMocks()
  window.localStorage.clear()
})

describe('the start of a name', () => {
  it.each([
    ['@', ''],
    ['hey @bo d', 'bo d'],
    ['me@bo', null],
    ['@@bo', null],
    ['@bo @', ''],
  ])('%o', (text, query) => {
    expect(typingAt(text, text.length)?.query ?? null).toBe(query)
  })

  it.each([
    ['', ['Bo Diddley', 'Ada', 'Ünal']],
    ['bo', ['Bo Diddley']],
    ['did', ['Bo Diddley']],
    ['bo d', ['Bo Diddley']],
    ['ü', ['Ünal']],
    ['ada ', []],
  ])('%o finds %j', (query, names) => {
    const people = ['Bo Diddley', 'Ada', 'Ünal'].map((name, seat) => seatedPerson(seat, name))
    expect(findPeople(people, query, 8).map((person) => person.name)).toEqual(names)
  })
})

describe('the list of people', () => {
  it('holds everybody but the writer, says who watches and which seat a name twice there has', async () => {
    const chat = vi.fn(() => true)
    const { user } = renderTable({
      seats: 4,
      ui: <ChatBox />,
      session: { chat },
      state: (state) => ({ ...state, watchers: listed(WATCHERS) }),
    })
    await user.type(input(), '@')
    const options = within(screen.getByRole('listbox', { name: 'People' })).getAllByRole('option')
    expect(options.map((option) => option.textContent)).toEqual([
      'Bo seat 2',
      'Cy',
      'Dee',
      'Mira watching',
      'Bo watching',
      'Bo watching',
    ])
    await user.click(options[5]!)
    await user.keyboard('look{Enter}')
    expect(chat).toHaveBeenCalledExactlyOnceWith('@Bo look', [{ Watcher: 2 }])
    await user.type(input(), 'hi{Enter}')
    expect(chat).toHaveBeenLastCalledWith('hi')
  })
})

describe('a line that calls', () => {
  it.each([
    ['this seat', seatedPerson(0, 'Ada'), null, true],
    ['another seat', seatedPerson(2, 'Cy'), null, false],
    ['a watcher, read by a player', watchingPerson(0, 'Mira'), null, false],
    ['this watcher', watchingPerson(4, 'Mira'), 4, true],
    ['another watcher', watchingPerson(5, 'Mira'), 4, false],
  ])('%s', (_name, person, chatSelf, stands) => {
    const { container } = renderTable({
      seats: 4,
      ui: <ChatBox />,
      state: (state) => ({ ...state, chatSelf, chat: [calling(`hey @${person.name}!`, person)] }),
    })
    expect(container.querySelector('[data-calls-you]') !== null).toBe(stands)
    expect(container.querySelector('[data-slot="chat-called"]')).toHaveTextContent(`@${person.name}`)
  })

  it.each([
    ['@Bo Diddley and @bo', ['Bo Diddley', 'Bo'], ['@Bo Diddley', '@bo']],
    ['@Bob @Bo', ['Bo'], ['@Bo']],
    ['@a.b* {W}', ['a.b*'], ['@a.b*']],
    ['@Bo', [], []],
  ])('marks %o for %j', (text, names, marks) => {
    const { container } = renderTable({
      seats: 4,
      ui: <ChatBox />,
      state: (state) => ({
        ...state,
        chat: [calling(text, ...names.map((name, n) => watchingPerson(n, name)))],
      }),
    })
    const drawn = [...container.querySelectorAll('[data-slot="chat-called"]')].map((each) => each.textContent)
    expect(drawn).toEqual(marks)
  })
})

describe('being told', () => {
  it('sounds once for a call under the settings of the sounds, and names the caller while the page is hidden', () => {
    const store = createPlayStore()
    const play = vi.fn()
    const { result } = renderHook(() => useCallNotice(store, 'Game', play))
    const line = calling('@Ada', seatedPerson(0, 'Ada'))
    act(() => store.setState({ chatCalled: line }))
    act(() => store.setState({ chat: [line] }))
    expect(play).toHaveBeenCalledOnce()
    expect(result.current).toBe('Game')
    hide(true)
    expect(result.current).toBe('Bo calls you · Game')
    act(() => store.setState({ chatCalled: null }))
    expect(result.current).toBe('Game')
    setSoundsOn(false)
    act(() => store.setState({ chatCalled: calling('@Ada', seatedPerson(0, 'Ada')) }))
    expect(play).toHaveBeenCalledOnce()
    setSoundsOn(true)
  })

  it('is over once the chat is in sight, not while its page is hidden', () => {
    hide(true)
    const { store, update } = renderTable({ seats: 2, ui: <ChatBox /> })
    update(() => ({ chatCalled: calling('@Ada', seatedPerson(0, 'Ada')) }))
    expect(store.getState().chatCalled).not.toBeNull()
    hide(false)
    expect(store.getState().chatCalled).toBeNull()
  })

  it('tells a page that comes back of the last call it missed, and a new page of none', () => {
    const me = seatedPerson(0, 'Ada')
    const self = { seat: 0, watcher: null }
    const lines = [chatLine(1, 'a'), { ...chatLine(1, '@Ada'), calls: [me] }, chatLine(1, 'b')]
    expect(callsSelf(lineOf(lines[1]!), self)).toBe(true)
    expect(missedCall([], lines, self)).toBeNull()
    expect(missedCall([lineOf(lines[0]!)], lines, self)?.text).toBe('@Ada')
    expect(missedCall([lineOf(lines[1]!)], lines, self)).toBeNull()
  })
})
