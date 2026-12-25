//! Goal: the waiting room's chat is one row with the newest line, opens over the page by mouse and keyboard, and gives the focus back.
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { lineOf } from '@/play/talk'
import { chatLine, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { renderTable } from '@/test-utils/tableHarness'
import { LobbyChat } from './LobbyChat'

const row = () => screen.getByRole('button', { name: /chat/i })

describe('the row', () => {
  it.each([
    ['nobody has spoken', [], 'Say something to the table'],
    ['a player spoke', [lineOf(chatLine(1, 'hi', seatedPerson(1, 'Bo')))], 'Bo: hi'],
    ['this seat spoke last', [lineOf(chatLine(1, 'hi')), lineOf(chatLine(0, 'yo'))], 'You: yo'],
    ['a watcher spoke', [lineOf(chatLine(2, 'hi', watchingPerson(0, 'Mira')))], 'Mira: hi'],
    ['the table spoke', [{ from: 1, text: 'drew a deck', table: true as const }], 'Bo drew a deck'],
  ])('%s', (_name, chat, words) => {
    renderTable({ seats: 2, ui: <LobbyChat />, state: (state) => ({ ...state, chat }) })
    expect(row()).toHaveTextContent(words)
    expect(screen.queryByRole('log')).toBeNull()
  })
})

it.each(['row', 'Escape'])('opens on a press and closes by %s, with the focus on the row', async (how) => {
  const { user } = renderTable({ seats: 2, ui: <LobbyChat /> })
  await user.click(row())
  expect(row()).toHaveAttribute('aria-expanded', 'true')
  await user.type(screen.getByRole('textbox'), 'hi')
  if (how === 'row') await user.click(row())
  else await user.keyboard('{Escape}')
  expect(screen.queryByRole('log')).toBeNull()
  expect(row()).toHaveFocus()
})
