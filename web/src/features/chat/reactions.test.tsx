//! Goal: a reaction joins or leaves a line under the name of who pressed it, only once each, and the table's button sends one with the spell it is about.
import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { lineOf } from '@/play/talk'
import { setMuted, setTalkPrefs, talkPrefs, TALK_PREFS_KEY } from '@/play/talkPrefs'
import type { ChatReaction, ChatWho } from '@/protocol/generated'
import { chatLine, listed, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { renderTable } from '@/test-utils/tableHarness'
import { ChatBox } from './ChatBox'
import { reactorNames } from './LineReactions'
import { ReactButton } from './ReactButton'
import { REACTION_SET } from './reactionSet'
import { TalkPeople, TalkSwitches } from './TalkSettings'

const ADA = seatedPerson(0, 'Ada')
const BO = seatedPerson(1, 'Bo')
const MIRA = watchingPerson(0, 'Mira')
const ME: ChatWho = { Seat: 0 }

afterEach(() => {
  setTalkPrefs({ spectators: true, reactions: true, bubbles: true, muted: [] })
  window.localStorage.removeItem(TALK_PREFS_KEY)
})

function chat(reactions: ChatReaction[], by = BO) {
  const line = lineOf(chatLine(1, 'look at this', by))
  const reactToLine = vi.fn(() => true)
  renderTable({
    seats: 2,
    ui: <ChatBox />,
    session: { reactToLine },
    state: (state) => ({ ...state, chat: [line], chatReactions: new Map([[line.line ?? 0, reactions]]) }),
  })
  return { number: line.line, reactToLine }
}

describe('who reacted', () => {
  it.each<[string, ChatReaction['by'], string]>([
    ['one', [BO], 'Bo'],
    ['this page among them', [ADA, BO, MIRA], 'You, Bo and Mira'],
    [
      'a crowd',
      Array.from({ length: 15 }, (_, n) => watchingPerson(n, `W${n}`)),
      'W0, W1, W2, W3, W4, W5, W6, W7, W8, W9, W10, W11 and 3 more',
    ],
  ])('%s', (_name, by, words) => expect(reactorNames({ emoji: '👍', by }, ME)).toBe(words))
})

describe('the reactions of a line', () => {
  it.each<[string, ChatReaction['by'], boolean]>([
    ['joins one it is not in', [BO], true],
    ['takes its own away', [BO, ADA], false],
  ])('a press %s', async (_name, by, on) => {
    const { number, reactToLine } = chat([{ emoji: '👍', by }])
    const chip = screen.getByRole('button', { name: /^👍/ })
    expect(chip).toHaveAttribute('aria-pressed', String(!on))
    await userEvent.click(chip)
    expect(reactToLine).toHaveBeenCalledExactlyOnceWith(number, '👍', on)
  })

  it('a new one is two presses away', async () => {
    const { number, reactToLine } = chat([])
    await userEvent.click(screen.getByRole('button', { name: 'React to Bo' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Haha' }))
    expect(reactToLine).toHaveBeenCalledExactlyOnceWith(number, '😂', true)
  })

  it('a line mutes who said it', async () => {
    chat([])
    await userEvent.click(screen.getByRole('button', { name: 'React to Bo' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Mute Bo' }))
    expect(screen.queryByText('look at this')).toBeNull()
  })

  it.each<[string, () => void, string | null]>([
    ['everybody is counted', () => undefined, '👍 3, You, Bo and Mira'],
    ['a muted person is not', () => setMuted('Bo', true), '👍 2, You and Mira'],
    ['nor are hidden spectators', () => setTalkPrefs({ spectators: false }), '👍 2, You and Bo'],
  ])('%s', (_name, choose, words) => {
    choose()
    chat([{ emoji: '👍', by: [ADA, BO, MIRA] }], seatedPerson(1, 'Cy'))
    expect(screen.getByRole('button', { name: /^👍/ })).toHaveAccessibleName(words ?? '')
  })
})

describe('the button of the table', () => {
  it.each(REACTION_SET.map(({ emoji, word }) => [word, emoji]))(
    '%s sends %s about the top of the stack',
    async (word, emoji) => {
      const reactToTable = vi.fn(() => true)
      const { store } = renderTable({ seats: 2, ui: <ReactButton />, session: { reactToTable } })
      await userEvent.click(screen.getByRole('button', { name: 'React' }))
      await userEvent.click(await screen.findByRole('button', { name: word }))
      expect(reactToTable).toHaveBeenCalledExactlyOnceWith(emoji, store.getState().view?.stack.cards?.at(-1))
    },
  )

  it.each([
    ['the spell on top', true],
    ['the table', false],
  ])('says that it is about %s', async (_name, stacked) => {
    const { store } = renderTable({
      seats: 2,
      ui: <ReactButton />,
      session: { reactToTable: vi.fn(() => true) },
      state: (state) =>
        stacked || state.view === null
          ? state
          : { ...state, view: { ...state.view, stack: { ...state.view.stack, count: 0, cards: [] } } },
    })
    await userEvent.click(screen.getByRole('button', { name: 'React' }))
    const { view, objectsById } = store.getState()
    const top = view?.stack.cards?.at(-1)
    expect(top !== undefined).toBe(stacked)
    expect(await screen.findByRole('button', { name: 'Wow' })).toBeInTheDocument()
    // A reaction to the table needs no word.
    expect(document.querySelector('[data-slot="react-about"]')?.textContent).toBe(
      top === undefined ? undefined : `React to ${objectsById[top]?.name}`,
    )
  })

  it.each([
    ['nothing else', {}, [], false],
    ['night', { day_night: 'Night' as const }, [], false],
    ['the eye of who watches', {}, [{ name: 'Mira' }], false],
    ['night and the eye', { day_night: 'Night' as const }, [{ name: 'Mira' }], true],
  ])('has one place on a phone, the chat while the bar also holds %s', (_name, turn, watchers, full) => {
    renderTable({
      seats: 2,
      ui: (
        <>
          <ReactButton />
          <ReactButton inChat />
        </>
      ),
      session: { reactToTable: vi.fn(() => true) },
      state: (state) =>
        state.view === null
          ? state
          : {
              ...state,
              watchers,
              view: { ...state.view, lasting: [], turn: { ...state.view.turn, ...turn } },
            },
    })
    // jsdom applies no widths: which of the two shows is told by its classes.
    expect(screen.getByRole('button', { name: 'React' }).classList.contains('max-sm:hidden')).toBe(full)
    expect(screen.queryAllByRole('button', { name: 'React at the table' })).toHaveLength(full ? 1 : 0)
  })

  it('has the settings of the talk behind it', async () => {
    renderTable({ seats: 2, ui: <ReactButton />, session: { reactToTable: vi.fn(() => true) } })
    await userEvent.click(screen.getByRole('button', { name: 'React' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Chat settings' }))
    await userEvent.click(screen.getByRole('switch', { name: 'Show new messages at the table' }))
    expect(talkPrefs().bubbles).toBe(false)
  })

  it('is not there where nobody can react', () => {
    renderTable({ seats: 2, ui: <ReactButton />, session: { reactToTable: undefined } })
    expect(screen.queryByRole('button', { name: 'React' })).toBeNull()
  })
})

describe('what this browser hears', () => {
  const said = [
    lineOf(chatLine(1, 'from Bo', BO)),
    lineOf(chatLine(2, 'from Mira', MIRA)),
    lineOf(chatLine(0, 'mine', ADA)),
  ]

  it('a mute hides a person’s lines at once and is taken back in the same place', async () => {
    renderTable({
      seats: 2,
      ui: (
        <>
          <TalkSwitches />
          <TalkPeople />
          <ChatBox />
        </>
      ),
      state: (state) => ({ ...state, chat: said, watchers: listed([MIRA]) }),
    })
    const list = screen.getByRole('log', { name: 'Chat' })
    await userEvent.click(screen.getByRole('button', { name: 'Mute Bo' }))
    expect(within(list).queryByText('from Bo')).toBeNull()
    await userEvent.click(screen.getByRole('switch', { name: /spectators' messages/ }))
    expect(within(list).queryByText('from Mira')).toBeNull()
    expect(within(list).getByText('mine')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Mute Bo' }))
    expect(within(list).getByText('from Bo')).toBeInTheDocument()
  })
})
