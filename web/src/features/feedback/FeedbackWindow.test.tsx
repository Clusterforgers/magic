// Goal: feedback is written in two presses beside the words, a draft outlives closing and a new page apart by account, only what the writer left in is sent, a refusal keeps every word, planned titles take a "Me too" and the writer's own list shows what became of each piece, and a visitor without an account is told what to do.
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { FeedbackError } from '@/net/feedback'
import type { FeedbackApi } from '@/net/feedback'
import type { MyFeedback, PlannedFeedback } from '@/protocol/generated'
import { renderInRouter } from '@/test-utils/router'
import { FeedbackWindow } from './FeedbackWindow'
import { feedbackClient } from './queries'
import { closeFeedback, feedbackWindow, openFeedback } from './store'
import type { AtTable } from './store'
import type { FeedbackApis } from './WriteFeedback'

const PLANNED: PlannedFeedback[] = [
  { id: 'p1', title: 'Undo for a tapped land', kind: 'hard', mine: false },
  { id: 'p2', title: 'Undo for a land drop', kind: 'hard', mine: false },
]
const piece = (change: Partial<MyFeedback>): MyFeedback => ({
  id: 'f1',
  me_too: false,
  kind: 'wrong',
  first: 'It froze',
  second: '',
  created_at: '2026-12-24T10:00:00Z',
  state: 'new',
  title: null,
  reason: null,
  done_in: null,
  ...change,
})

function fakes(mine: MyFeedback[] = []) {
  const feedback = {
    mine: vi.fn<FeedbackApi['mine']>(async () => ({ items: mine, left_today: 4, closed: false })),
    send: vi.fn<FeedbackApi['send']>(async () => undefined),
    takeBack: vi.fn<FeedbackApi['takeBack']>(async () => undefined),
    planned: vi.fn<FeedbackApi['planned']>(async () => PLANNED),
    meToo: vi.fn<FeedbackApi['meToo']>(async () => undefined),
  }
  const mark = vi.fn(async (oracleId: string, note?: string | null) => ({
    oracle_id: oracleId,
    name: 'Opt',
    note: note ?? null,
    created_at: '2026-12-24T10:00:00Z',
  }))
  const search = vi.fn(async () => ({
    cards: [{ oracle_id: 'o1', name: 'Opt' }],
    total: 1,
    page: 1,
    per_page: 5,
  }))
  const apis = {
    feedback,
    marks: { mark, list: vi.fn(), unmark: vi.fn() },
    cards: { search, get: vi.fn() },
  } as unknown as FeedbackApis
  return { apis, feedback, mark, search }
}

async function show(apis: FeedbackApis, account: string | null = 'ada', table: AtTable | null = null) {
  openFeedback(table)
  const auth = createAuthStore({
    api: offlineAccounts,
    initial:
      account === null
        ? { status: 'signed-out' }
        : { status: 'signed-in', user: { id: account, username: account, is_admin: false } },
  })
  const view = await renderInRouter(
    <AuthContext value={auth}>
      <FeedbackWindow apis={apis} />
    </AuthContext>,
  )
  return { ...view, user: userEvent.setup() }
}

const kind = (name: string) => screen.getByRole('button', { name })
const send = () => screen.getByRole('button', { name: 'Send' })

beforeEach(() => localStorage.clear())
afterEach(() => {
  feedbackClient.clear()
  act(closeFeedback)
})

describe('writing', () => {
  it('takes two presses beside the words', async () => {
    const { apis, feedback } = fakes()
    const { user } = await show(apis, 'ada', { page: 'table', game: 'g1', turn: 3, round: 2, step: 'Main1' })
    await user.click(kind('Hard to use'))
    expect(screen.getByLabelText('What did you want to do?')).toHaveFocus()
    await user.keyboard('Read the log')
    await user.click(send())
    expect(await screen.findByText('Sent. Thank you.')).toBeInTheDocument()
    expect(feedback.send).toHaveBeenCalledExactlyOnceWith({
      kind: 'hard',
      first: 'Read the log',
      second: '',
      context: {
        page: 'table',
        version: true,
        width: window.innerWidth,
        height: window.innerHeight,
        game: 'g1',
        turn: 3,
        step: 'Main1',
      },
    })
    expect(localStorage).toHaveLength(0)
  })

  it('is sent by Ctrl and Enter too, and never blank', async () => {
    const { apis, feedback } = fakes()
    const { user } = await show(apis)
    await user.click(kind('An idea'))
    await user.click(send())
    await user.keyboard('   {Control>}{Enter}{/Control}')
    expect(feedback.send).not.toHaveBeenCalled()
    await user.keyboard('Emotes{Control>}{Enter}{/Control}')
    await waitFor(() => expect(feedback.send).toHaveBeenCalledOnce())
  })

  it('leaves out what the writer takes out', async () => {
    const { apis, feedback } = fakes()
    const { user } = await show(apis)
    await user.click(kind('An idea'))
    await user.keyboard('Emotes')
    for (const part of within(screen.getByRole('group', { name: 'Sent along' })).getAllByRole('button'))
      await user.click(part)
    expect(screen.queryByRole('group', { name: 'Sent along' })).toBeNull()
    await user.click(send())
    await waitFor(() => expect(feedback.send).toHaveBeenCalledOnce())
    expect(feedback.send.mock.calls[0]?.[0].context).toEqual({
      page: null,
      version: false,
      width: null,
      height: null,
      game: null,
      turn: null,
      step: null,
    })
  })

  it('keeps the words when the kind changes and when the server refuses', async () => {
    const { apis, feedback } = fakes()
    feedback.send.mockRejectedValueOnce(new FeedbackError('day_limit', 429, 'x'))
    const { user } = await show(apis)
    await user.click(kind('An idea'))
    await user.keyboard('Emotes')
    await user.click(kind('Something is wrong'))
    await user.click(send())
    expect(await screen.findByRole('alert')).toHaveTextContent('You sent all you can today')
    expect(screen.getByLabelText('What happened?')).toHaveValue('Emotes')
  })

  it('holds 200 whole characters', async () => {
    const { apis } = fakes()
    const { user } = await show(apis)
    await user.click(kind('An idea'))
    await user.paste('😀'.repeat(230))
    expect(screen.getByLabelText('What would you like?')).toHaveValue('😀'.repeat(200))
    expect(screen.getByText('0 left')).toBeInTheDocument()
  })
})

describe('a draft', () => {
  it('is there again after closing, for its own account alone', async () => {
    const { apis } = fakes()
    const one = await show(apis)
    await one.user.click(kind('Hard to use'))
    await one.user.keyboard('Read the log')
    await one.user.keyboard('{Escape}')
    expect(feedbackWindow.getState().open).toBe(false)
    one.unmount()
    const two = await show(apis)
    expect(screen.getByLabelText('What did you want to do?')).toHaveValue('Read the log')
    two.unmount()
    await show(apis, 'bo')
    expect(screen.queryByRole('textbox')).toBeNull()
  })

  it('takes Escape for itself, so the table behind takes nothing back', async () => {
    const heard = vi.fn()
    document.addEventListener('keydown', heard)
    const { apis } = fakes()
    const { user } = await show(apis)
    await user.click(kind('An idea'))
    heard.mockClear()
    await user.keyboard('{Escape}')
    document.removeEventListener('keydown', heard)
    expect(heard).not.toHaveBeenCalled()
  })
})

describe('what is planned already', () => {
  it('is offered one at a time and takes a "Me too"', async () => {
    const { apis, feedback } = fakes()
    const { user } = await show(apis)
    await user.click(kind('Hard to use'))
    await user.keyboard('undo a tapped land')
    expect(await screen.findByText('Undo for a tapped land')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Next (1 of 2)' }))
    expect(screen.getByText('Undo for a land drop')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Me too' }))
    expect(await screen.findByText('Counted with the others.')).toBeInTheDocument()
    expect(feedback.meToo).toHaveBeenCalledExactlyOnceWith('p2', true)
    expect(feedback.send).not.toHaveBeenCalled()
  })

  it('gives the words back to whoever wants to send them too, and drops them with Done', async () => {
    const { apis } = fakes()
    const { user } = await show(apis)
    await user.click(kind('Hard to use'))
    await user.keyboard('undo a tapped land')
    await user.click(await screen.findByRole('button', { name: 'Me too' }))
    await user.click(await screen.findByRole('button', { name: 'Send my text too' }))
    expect(screen.getByLabelText('What did you want to do?')).toHaveValue('undo a tapped land')
    await user.click(screen.getByRole('button', { name: 'Me too' }))
    await user.click(await screen.findByRole('button', { name: 'Done' }))
    expect(feedbackWindow.getState().open).toBe(false)
    expect(localStorage).toHaveLength(0)
  })

  it('gives way to the warning about a key', async () => {
    const { apis } = fakes()
    const { user } = await show(apis)
    await user.click(kind('Hard to use'))
    await user.paste('undo a tapped land /game/1#key')
    expect(screen.getByText(/private link or key/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Me too' })).toBeNull()
  })
})

describe('the writer’s list', () => {
  const ITEMS = [
    piece({ id: 'a', first: '<b>It froze</b>' }),
    piece({ id: 'b', state: 'planned', title: 'Steady tables' }),
    piece({ id: 'c', state: 'not_now', reason: 'Other things come first.' }),
    piece({ id: 'd', state: 'done', title: 'Larger text', done_in: 'v2.27.0' }),
    piece({ id: 'e', me_too: true, first: '', state: 'planned', title: 'Emotes' }),
  ]

  it('says what became of each, as plain text', async () => {
    const { apis } = fakes(ITEMS)
    const { user } = await show(apis)
    await user.click(screen.getByRole('tab', { name: 'Yours' }))
    const rows = within(await screen.findByRole('list', { name: 'Your feedback' })).getAllByRole('listitem')
    const words = ['New', 'Planned', 'Not now', 'Done', 'Planned']
    rows.forEach((row, at) => expect(row).toHaveTextContent(words[at] ?? ''))
    expect(rows[0]).toHaveTextContent('<b>It froze</b>')
    expect(rows[1]).toHaveTextContent('Steady tables')
    expect(rows[2]).toHaveTextContent('Other things come first.')
    expect(rows[3]).toHaveTextContent('Larger text. In v2.27.0.')
    expect(within(rows[3]!).queryByRole('button')).toBeNull()
  })

  it('takes a piece or a "Me too" back after asking', async () => {
    const { apis, feedback } = fakes(ITEMS)
    const { user } = await show(apis)
    await user.click(screen.getByRole('tab', { name: 'Yours' }))
    const rows = within(await screen.findByRole('list', { name: 'Your feedback' })).getAllByRole('listitem')
    await user.click(within(rows[0]!).getByRole('button', { name: 'Take back' }))
    expect(feedback.takeBack).not.toHaveBeenCalled()
    await user.click(within(rows[0]!).getByRole('button', { name: 'Delete it for good' }))
    await waitFor(() => expect(feedback.takeBack).toHaveBeenCalledExactlyOnceWith('a'))
    await user.click(within(rows[4]!).getByRole('button', { name: 'Take back' }))
    await user.click(within(rows[4]!).getByRole('button', { name: 'Take back' }))
    await waitFor(() => expect(feedback.meToo).toHaveBeenCalledExactlyOnceWith('e', false))
  })
})

it('a card that plays wrong is reported as the card’s own mark', async () => {
  const { apis, feedback, mark } = fakes()
  const { user } = await show(apis)
  await user.click(kind('A card plays wrong'))
  await user.type(screen.getByLabelText('Which card?'), 'opt')
  await user.click(await screen.findByRole('button', { name: 'Opt' }))
  await user.type(screen.getByLabelText(/What does it do wrong/), 'draws two')
  await user.click(screen.getByRole('button', { name: 'Report card' }))
  expect(await screen.findByText('Sent. Thank you.')).toBeInTheDocument()
  expect(mark).toHaveBeenCalledExactlyOnceWith('o1', 'draws two')
  expect(feedback.send).not.toHaveBeenCalled()
})

it('a visitor without an account is led to sign in', async () => {
  const { apis } = fakes()
  await show(apis, null)
  expect(screen.getByRole('link', { name: 'Sign in' })).toHaveAttribute('href', '/login')
  expect(screen.queryByRole('tab')).toBeNull()
})
