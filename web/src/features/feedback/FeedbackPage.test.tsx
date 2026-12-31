// Goal: only an admin reads feedback; hostile words stand on the page as plain text; every answer sends exactly its call, a title starts blank and never with the writer's words, the plans are read afresh whenever they are opened, a refusal is said in words and keeps what was typed, and taking back an account's card marks asks first.
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import type { AdminFeedbackApi } from '@/net/adminFeedback'
import { FeedbackError } from '@/net/feedback'
import type { AdminFeedback, AdminPlan, FeedbackReview } from '@/protocol/generated'
import { renderInRouter } from '@/test-utils/router'
import { FeedbackPage } from './FeedbackPage'
import { REASONS } from './PieceRow'
import { feedbackClient } from './queries'

const piece = (id: string, change: Partial<AdminFeedback> = {}): AdminFeedback => ({
  id,
  account: `account-${id}`,
  username: `friend_${id}`,
  closed: false,
  friend: false,
  kind: 'hard',
  first: 'undo a tapped land',
  second: 'no button',
  page: 'table',
  version: 'v2',
  width: 390,
  height: 844,
  game: null,
  turn: 5,
  step: 'Main1',
  marks: [],
  created_at: '2026-12-24T10:00:00Z',
  state: 'new',
  reason: null,
  ...change,
})
const plan = (id: string, title: string, done_in: string | null = null): AdminPlan => ({
  id,
  title,
  kind: 'hard',
  page: null,
  version: null,
  count: 2,
  done_in,
  created_at: '2026-12-20T10:00:00Z',
})

function fake(items: AdminFeedback[], review: FeedbackReview = 'friends', more = false) {
  const nothing = async () => undefined
  return {
    list: vi.fn<AdminFeedbackApi['list']>(async (filter) => ({
      items: filter.before ? [piece('older')] : items,
      more: more && !filter.before,
      counts: { new: items.length, planned: 2, not_now: 0, done: 1, closed: 0 },
      version: 'v2.27.0',
      review,
    })),
    plans: vi.fn<AdminFeedbackApi['plans']>(async () => [
      plan('p1', 'Undo for a tapped land'),
      plan('p2', 'Emotes'),
      plan('p3', 'Larger text', 'v2.26.0'),
    ]),
    plan: vi.fn<AdminFeedbackApi['plan']>(nothing),
    notNow: vi.fn<AdminFeedbackApi['notNow']>(nothing),
    reopen: vi.fn<AdminFeedbackApi['reopen']>(nothing),
    done: vi.fn<AdminFeedbackApi['done']>(nothing),
    setClosed: vi.fn<AdminFeedbackApi['setClosed']>(nothing),
    setFriend: vi.fn<AdminFeedbackApi['setFriend']>(nothing),
    cardMarks: vi.fn<AdminFeedbackApi['cardMarks']>(async () => [
      {
        account: 'a1',
        username: 'mallory',
        marked: 1,
        stopped: 12,
        today: 3,
        cards: ['Opt', 'Shock'],
        last_at: '2026-12-24T10:00:00Z',
      },
    ]),
    takeBackMarks: vi.fn<AdminFeedbackApi['takeBackMarks']>(nothing),
  }
}

async function show(api: AdminFeedbackApi, admin = true) {
  const auth = createAuthStore({
    api: offlineAccounts,
    initial: { status: 'signed-in', user: { id: 'root', username: 'root', is_admin: admin } },
  })
  const view = await renderInRouter(
    <AuthContext value={auth}>
      <FeedbackPage api={api} />
    </AuthContext>,
  )
  return { ...view, user: userEvent.setup() }
}
const rows = async () => {
  await screen.findAllByText('friend_1', { exact: false })
  return [...document.querySelectorAll<HTMLElement>('[data-slot="feedback-piece"]')]
}

afterEach(() => feedbackClient.clear())

describe('reading', () => {
  it('is the admin’s alone', async () => {
    const api = fake([piece('1')])
    await show(api, false)
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Only an admin')
    expect(api.list).not.toHaveBeenCalled()
  })

  it.each([
    '<img src=x onerror=alert(1)><script>alert(1)</script>',
    '[click](javascript:alert(1)) https://evil.example',
    'W'.repeat(200),
    '**bold** &lt;b&gt; {{7*7}} ${x}',
  ])('shows %s exactly as text', async (first) => {
    await show(fake([piece('1', { first, second: '', marks: ['link', 'orders'] })]))
    const [row] = await rows()
    const words = row!.querySelector('[data-slot="strangers-words"]')!
    expect(words.textContent).toBe(first)
    expect(words.querySelectorAll('a, img, script, b, strong')).toHaveLength(0)
    expect(row).toHaveTextContent('Look closer: a link, gives orders')
  })

  it('narrows the list and goes on to older ones', async () => {
    const api = fake([piece('1'), piece('2')], 'friends', true)
    const { user } = await show(api)
    await rows()
    await user.click(screen.getByRole('button', { name: 'Show older' }))
    expect(await screen.findByText(/friend_older/)).toBeInTheDocument()
    expect(api.list).toHaveBeenLastCalledWith({ state: 'new', kind: null, page: null, before: '2' })
    await user.selectOptions(screen.getByLabelText('Kind'), 'An idea')
    await user.selectOptions(screen.getByLabelText('Page'), 'Decks')
    await waitFor(() =>
      expect(api.list).toHaveBeenLastCalledWith({ state: 'new', kind: 'idea', page: 'decks', before: null }),
    )
  })
})

describe('planning', () => {
  it.each([/^Planned/, /^Done/])('reads the plans afresh when the shelf %s opens', async (shelf) => {
    const api = fake([piece('1')])
    const { user } = await show(api)
    await rows()
    await waitFor(() => expect(api.plans).toHaveBeenCalledTimes(1))
    await user.click(screen.getByRole('button', { name: shelf }))
    await waitFor(() => expect(api.plans).toHaveBeenCalledTimes(2))
  })

  it('starts with an empty title and plans under the admin’s own', async () => {
    const api = fake([piece('1')])
    const { user } = await show(api)
    const [row] = await rows()
    await user.click(within(row!).getByRole('button', { name: 'Plan' }))
    const title = within(row!).getByLabelText('Title in your own words')
    expect(title).toHaveValue('')
    expect(title).toHaveFocus()
    await user.keyboard('Take back a tapped land{Enter}')
    await waitFor(() =>
      expect(api.plan).toHaveBeenCalledExactlyOnceWith('1', {
        to: 'new',
        title: 'Take back a tapped land',
        kind: 'hard',
        page: 'table',
      }),
    )
  })

  it('offers an open plan that looks alike, the others behind a list', async () => {
    const api = fake([piece('1')])
    const { user } = await show(api)
    const [row] = await rows()
    await user.click(within(row!).getByRole('button', { name: 'Plan' }))
    const planned = within(await within(row!).findByRole('group', { name: 'Already planned' }))
    expect(planned.getAllByRole('button').map((one) => one.textContent)).toEqual(['Undo for a tapped land'])
    expect(planned.getAllByRole('option').map((one) => one.textContent)).toEqual(['Choose…', 'Emotes'])
    await user.click(planned.getByRole('button'))
    await waitFor(() => expect(api.plan).toHaveBeenCalledExactlyOnceWith('1', { to: 'existing', plan: 'p1' }))
  })

  it('says why a title is refused and keeps it', async () => {
    const api = fake([piece('1')])
    api.plan.mockRejectedValueOnce(new FeedbackError('copied_words', 400, 'x'))
    const { user } = await show(api)
    const [row] = await rows()
    await user.click(within(row!).getByRole('button', { name: 'Plan' }))
    await user.keyboard('undo a tapped land{Enter}')
    expect(await screen.findByRole('alert')).toHaveTextContent('Say it in your own')
    expect(within(row!).getByLabelText('Title in your own words')).toHaveValue('undo a tapped land')
  })
})

it('"Not now" takes a ready reason in one press or one of the admin’s own', async () => {
  const api = fake([piece('1'), piece('2')])
  const { user } = await show(api)
  const [one, two] = await rows()
  await user.click(within(one!).getByRole('button', { name: 'Not now' }))
  await user.click(within(one!).getByRole('button', { name: REASONS[2] }))
  await waitFor(() => expect(api.notNow).toHaveBeenLastCalledWith('1', REASONS[2]))
  await user.click(within(two!).getByRole('button', { name: 'Not now' }))
  await user.keyboard('Next year{Enter}')
  await waitFor(() => expect(api.notNow).toHaveBeenLastCalledWith('2', 'Next year'))
  expect(api.notNow).toHaveBeenCalledTimes(2)
})

it.each([
  ['friends', ['Close feedback for this account', 'This is a friend']],
  ['public', ['Close feedback for this account']],
] as const)('with %s the menu of a piece offers %j', async (review, offered) => {
  const api = fake([piece('1')], review)
  const { user } = await show(api)
  await rows()
  await user.click(screen.getByRole('button', { name: 'More about friend_1' }))
  const items = await screen.findAllByRole('menuitem')
  expect(items.map((item) => item.textContent)).toEqual(offered)
  await user.click(items[0]!)
  await waitFor(() => expect(api.setClosed).toHaveBeenCalledExactlyOnceWith('account-1', true))
})

it('a plan is done in the version the server runs, and planned again', async () => {
  const api = fake([])
  const { user } = await show(api)
  await user.click(await screen.findByRole('button', { name: /^Planned/ }))
  await user.click((await screen.findAllByRole('button', { name: 'Done…' }))[0]!)
  expect(screen.getByLabelText('In version')).toHaveValue('v2.27.0')
  await user.click(screen.getByRole('button', { name: 'Done' }))
  await waitFor(() => expect(api.done).toHaveBeenLastCalledWith('p1', 'v2.27.0'))
  await user.click(screen.getByRole('button', { name: /^Done 1/ }))
  await user.click(await screen.findByRole('button', { name: 'Not done yet' }))
  await waitFor(() => expect(api.done).toHaveBeenLastCalledWith('p3', null))
})

it('an account’s card marks are taken back only after asking', async () => {
  const api = fake([])
  const { user } = await show(api)
  await user.click(await screen.findByRole('button', { name: 'Card marks' }))
  await user.click(await screen.findByRole('button', { name: 'Take back all marks of mallory' }))
  const question = await screen.findByRole('alertdialog', { name: 'Take back all marks of mallory?' })
  expect(api.takeBackMarks).not.toHaveBeenCalled()
  await user.click(within(question).getByRole('button', { name: 'Take back all marks' }))
  await waitFor(() => expect(api.takeBackMarks).toHaveBeenCalledExactlyOnceWith('a1'))
  await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull())
})
