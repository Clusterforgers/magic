//! Goal: a closed chat still tells the table: one bubble per speaker, a call that stays, reactions that stay within their bound and redraw nothing, and nothing at all from whom this browser does not hear.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { TableReaction } from '@/play/talk'
import { lineOf } from '@/play/talk'
import { setMuted, setTalkPrefs, TALK_PREFS_KEY } from '@/play/talkPrefs'
import type { ChatPerson } from '@/protocol/generated'
import { chatLine, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { must } from '@/test-utils/batches'
import { commitsOf, drawnIn } from '@/test-utils/renderCount'
import { renderTable } from '@/test-utils/tableHarness'
import { ALL_AT_ONCE, EACH_AT_ONCE, REACTION_MS } from './reactions'
import { bubbleMs } from './useBubbles'

const BO = seatedPerson(1, 'Bo')
const CY = seatedPerson(2, 'Cy')
const DEE = seatedPerson(3, 'Dee')
const MIRA = watchingPerson(0, 'Mira')

const bubbles = (): string[] =>
  [...document.querySelectorAll('[data-slot="talk-bubble"]')].map((each) => each.textContent ?? '')
const reactions = (): string[] =>
  [...document.querySelectorAll('[data-slot="table-reaction"]')].map((each) => each.textContent ?? '')

/** jsdom lays nothing out: names, pods and the bar get boxes with room between them. */
function layOut(): void {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    if (this.matches('[data-seat], [data-seat-tile]')) return new DOMRect(0, 100, 400, 200)
    if (this.matches('[data-slot="name-plate"]')) return new DOMRect(10, 110, 60, 24)
    if (this.matches('[data-region="bar"]')) return new DOMRect(0, 0, 1000, 44)
    if (this.matches('[data-stack-chip], [data-slot="chip-art"]')) return new DOMRect(300, 400, 100, 24)
    return new DOMRect(0, 0, 0, 0)
  })
}

function table(start: object = {}) {
  const listeners = new Set<(reaction: TableReaction) => void>()
  const shown = renderTable({
    seats: 4,
    state: (state) => ({ ...state, ...start }),
    session: {
      onTableReaction(listener: (reaction: TableReaction) => void) {
        listeners.add(listener)
        return () => void listeners.delete(listener)
      },
    },
  })
  const say = (by: ChatPerson, text: string, calls = false): void => {
    const seat = by.who !== 'Gone' && 'Seat' in by.who ? by.who.Seat : 4
    const line = lineOf(chatLine(seat, text, by))
    shown.update((state) => ({ chat: [...state.chat, line], ...(calls ? { chatCalled: line } : {}) }))
  }
  const react = (by: ChatPerson, emoji = '😂', about?: number): void =>
    listeners.forEach((listener) => listener({ emoji, by, about }))
  return { ...shown, say, react }
}

beforeEach(() => {
  vi.useFakeTimers()
  layOut()
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
  act(() => setTalkPrefs({ spectators: true, reactions: true, bubbles: true, muted: [] }))
  window.localStorage.removeItem(TALK_PREFS_KEY)
})

describe('bubbles while the chat is closed', () => {
  it('shows the newest line of each speaker for as long as it reads, and none of one’s own', () => {
    const { say } = table()
    say(BO, 'first')
    say(BO, 'second')
    say(CY, 'hello')
    say(MIRA, 'nice')
    say(seatedPerson(0, 'Ada'), 'mine')
    expect(bubbles()).toEqual(['Bo: second', 'Cy: hello', 'Mira (watching): nice'])
    act(() => void vi.advanceTimersByTime(bubbleMs('second')))
    expect(bubbles()).toEqual([])
  })

  it('keeps a call until the chat is opened, which a press on it does', () => {
    const { say, store } = table()
    say(BO, '@Ada your turn', true)
    act(() => void vi.advanceTimersByTime(60_000))
    expect(bubbles()).toEqual(['Bo: @Ada your turn'])
    fireEvent.click(must(document.querySelector('button[data-slot="talk-bubble"]')))
    expect(screen.getByRole('log', { name: 'Chat' })).toBeInTheDocument()
    expect(bubbles()).toEqual([])
    expect(store.getState().chatCalled).toBeNull()
  })

  it.each<[string, () => Element | null, number]>([
    [
      'the call’s own bubble does not count as a cover',
      () => document.querySelector('[data-slot="talk-bubble"]'),
      1,
    ],
    ['a window over the name hides it', () => document.querySelector('[data-region="shared"]'), 0],
  ])('measured again, %s', (_name, onTop, left) => {
    const { say } = table()
    say(BO, '@Ada your turn', true)
    const top = must(onTop())
    document.elementsFromPoint = () => [top]
    act(() => void window.dispatchEvent(new Event('resize')))
    Reflect.deleteProperty(document, 'elementsFromPoint')
    expect(bubbles()).toHaveLength(left)
  })

  it.each([
    ['before the layer came', true],
    ['with the list of a reconnect', false],
  ])('shows a call that came %s', (_name, early) => {
    const line = lineOf(chatLine(1, '@Ada your turn', BO))
    const waiting = { chat: [lineOf(chatLine(2, 'hi', CY)), line], chatCalled: line }
    const { update } = table(early ? waiting : {})
    if (!early) update(() => waiting)
    expect(bubbles()).toEqual(['Bo: @Ada your turn'])
  })

  it('shows nothing for the list of a reconnect', () => {
    const { update } = table()
    update(() => ({ chat: ['a', 'b', 'c'].map((text) => lineOf(chatLine(1, text, BO))) }))
    expect(bubbles()).toEqual([])
  })

  it.each([
    ['bubbles off', () => setTalkPrefs({ bubbles: false }), []],
    ['Bo muted', () => setMuted('bo', true), ['Mira (watching): hi']],
    ['no spectators', () => setTalkPrefs({ spectators: false }), ['Bo: hi']],
  ])('%s', (_name, choose, expected) => {
    act(choose)
    const { say } = table()
    say(BO, 'hi')
    say(MIRA, 'hi')
    expect(bubbles()).toEqual(expected)
  })
})

describe('reactions to the table', () => {
  it('stand at their sender and at the spell, and go by themselves', () => {
    const { react, store } = table()
    const top = must(store.getState().view?.stack.cards?.at(-1) ?? 0)
    act(() => react(BO, '😮', top))
    const spell = document.querySelector(`[data-stack-chip="${top}"]`) === null ? 0 : 1
    expect(reactions()).toEqual(Array.from({ length: 1 + spell }, () => '😮'))
    act(() => void vi.advanceTimersByTime(REACTION_MS))
    expect(reactions()).toEqual([])
  })

  it('a burst stays within its bound and draws no component of the table', () => {
    const { react } = table()
    const commits = commitsOf(() =>
      act(() => {
        for (let round = 0; round < 50; round += 1) for (const by of [BO, CY, DEE, MIRA]) react(by)
      }),
    )
    expect(drawnIn(commits)).toBe(0)
    const count = reactions().length
    expect(count).toBeGreaterThan(EACH_AT_ONCE)
    expect(count).toBeLessThanOrEqual(Math.min(ALL_AT_ONCE, 4 * EACH_AT_ONCE))
    act(() => void vi.advanceTimersByTime(REACTION_MS))
    expect(reactions()).toEqual([])
  })

  it.each([
    ['reactions off', () => setTalkPrefs({ reactions: false }), 0],
    ['Bo muted', () => setMuted('Bo', true), 1],
    ['no spectators', () => setTalkPrefs({ spectators: false }), 1],
  ])('%s', (_name, choose, expected) => {
    act(choose)
    const { react } = table()
    act(() => {
      react(BO)
      react(MIRA)
    })
    expect(reactions()).toHaveLength(expected)
  })

  it('a line said redraws the bubbles alone, not the boards', () => {
    const { say } = table()
    const commits = commitsOf(() => say(BO, 'hi'))
    for (const name of ['Card', 'SeatPanel', 'TopBar', 'TableMenu'])
      expect([name, drawnIn(commits, name)]).toEqual([name, 0])
  })
})
