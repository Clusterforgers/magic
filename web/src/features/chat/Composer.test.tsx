//! Goal: the list and the picker write into the box by keyboard and by press, Enter sends only when no list is open, and Escape closes one thing at a time.
import { fireEvent, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { renderTable } from '@/test-utils/tableHarness'
import { ChatBox } from './ChatBox'

const input = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Message to the table' })
const list = () => screen.findByRole('listbox', { name: 'Emoji' })

function setup() {
  const chat = vi.fn(() => true)
  return { chat, ...renderTable({ seats: 2, ui: <ChatBox />, session: { chat } }) }
}

describe('the list that opens while typing', () => {
  it.each([
    ['Enter', '{Enter}'],
    ['Tab', '{Tab}'],
  ])('%s takes the marked entry and keeps the line in the box', async (_name, keys) => {
    const { user, chat } = setup()
    await user.type(input(), 'gg :joy')
    await list()
    await user.keyboard(keys)
    expect(input()).toHaveValue('gg 😂 ')
    expect(input()).toHaveFocus()
    expect(chat).not.toHaveBeenCalled()
    await user.keyboard('all{Enter}')
    expect(chat).toHaveBeenCalledExactlyOnceWith('gg 😂 all')
  })

  it.each([
    ['{ArrowDown}', 1],
    ['{ArrowDown}{ArrowDown}{ArrowUp}', 1],
    ['{ArrowUp}', -1],
  ])('%s moves the mark, which the box names for a reader', async (keys, at) => {
    const { user } = setup()
    await user.type(input(), ':heart')
    const options = within(await list()).getAllByRole('option')
    await user.keyboard(keys)
    const marked = options.at(at)
    expect(marked).toHaveAttribute('aria-selected', 'true')
    expect(input()).toHaveAttribute('aria-activedescendant', marked?.id)
  })

  it('takes a press', async () => {
    const { user } = setup()
    await user.type(input(), ':white')
    await user.click(within(await list()).getByRole('option', { name: /:w:/ }))
    expect(input()).toHaveValue('{W} ')
    expect(input()).toHaveFocus()
  })

  it('closes on Escape for that word only, and Enter then sends', async () => {
    const { user, chat } = setup()
    await user.type(input(), ':joy')
    await list()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('listbox')).toBeNull()
    await user.keyboard('f')
    expect(screen.queryByRole('listbox')).toBeNull()
    await user.keyboard('{Enter}')
    expect(chat).toHaveBeenCalledWith(':joyf')
    await user.type(input(), 'and :joy')
    await list()
  })

  it('turns a closed name into its emoji without the list', async () => {
    const { user } = setup()
    await user.type(input(), ':joy')
    await list()
    await user.keyboard(': :w:')
    expect(input()).toHaveValue('😂 {W}')
  })

  it('leaves the Enter of an input method alone', async () => {
    const { user } = setup()
    await user.type(input(), ':joy')
    await list()
    fireEvent.keyDown(input(), { key: 'Enter', isComposing: true })
    expect(input()).toHaveValue(':joy')
  })
})

describe('the picker', () => {
  it('writes at the caret, several in a row, and closes again', async () => {
    const { user } = setup()
    await user.type(input(), 'ab{ArrowLeft}')
    await user.click(screen.getByRole('button', { name: 'Emoji' }))
    const picker = await screen.findByRole('group', { name: 'Emoji' })
    await user.click(await within(picker).findByRole('button', { name: 'joy' }))
    await user.click(within(picker).getByRole('button', { name: 'tap' }))
    expect(input()).toHaveValue('a😂{T}b')
    await user.click(screen.getByRole('button', { name: 'Close the emoji' }))
    expect(screen.queryByRole('group', { name: 'Emoji' })).toBeNull()
  })

  it('never writes past the longest line', async () => {
    const { user } = setup()
    fireEvent.change(input(), { target: { value: 'a'.repeat(499) } })
    await user.click(screen.getByRole('button', { name: 'Emoji' }))
    await user.click(await screen.findByRole('button', { name: 'joy' }))
    expect(input().value).toHaveLength(499)
  })
})

describe('what a line shows', () => {
  it.each([
    ['pay {W}{T}', ['W', 'tap']],
    ['{nothing}', []],
  ])('%s draws %j', (text, symbols) => {
    const { container } = renderTable({
      seats: 2,
      ui: <ChatBox />,
      state: (state) => ({ ...state, chat: [{ from: 1, text }] }),
    })
    const drawn = [...container.querySelectorAll('[data-symbol]')].map((each) =>
      each.getAttribute('data-symbol'),
    )
    expect(drawn).toEqual(symbols)
  })

  it('gives a card of the table its preview and leaves an unknown name as words', () => {
    renderTable({
      seats: 2,
      ui: <ChatBox />,
      state: (state) => ({ ...state, chat: [{ from: 1, text: 'my [[grizzly bears]] and [[Black Lotus]]' }] }),
    })
    const log = screen.getByRole('log')
    expect(log).toHaveTextContent('my Grizzly Bears and Black Lotus')
    expect(within(log).getAllByRole('button')).toHaveLength(1)
  })
})
