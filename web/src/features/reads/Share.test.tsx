// Goal: the share of the week is one card after the other to an end one can reach: the page counts what was done before, a verdict and "Not sure" both move on and count, "Not sure" sends no verdict and needs no wait, the last card brings thanks, the next day and the ways on, and the lists beside it stay one press away. The invitation says how many cards wait, only to a signed-in reader while some do, and once put away stays so until the next share, on every device. A reader who is not sure may say what puzzles them, and the next reader of the card sees it.
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { fixtureBulkReadsApi } from '@/features/bulk-reads/dev/fixture'
import { fixtureDecksApi } from '@/features/decks/unvalidated/fixture'
import type { ReadShare } from '@/protocol/generated'
import { renderInRouter } from '@/test-utils/router'
import { READ_CARDS, READ_QUEUE, fixtureReadsApi } from './dev/fixture'
import type { ReadFixtureOptions } from './dev/fixture'
import { READ_DELAY_MS } from './model'
import { ReadCardView } from './ReadCardView'
import { ReadPage } from './ReadPage'
import { ShareInvite, inviteWords } from './ShareInvite'
import { nextDay } from './ShareWords'
import { invitationOf } from './useShare'
import { toReadClient } from './useToReadCount'

const NAMES = Object.values(READ_CARDS).map((card) => card.name)
const [FIRST, SECOND, THIRD] = NAMES as [string, string, string]

const store = (user: string | null) =>
  createAuthStore({
    api: { ...offlineAccounts, myGames: async () => [] },
    initial:
      user === null
        ? { status: 'signed-out', user: null }
        : { status: 'signed-in', user: { id: user, username: user, is_admin: false } },
  })

async function renderShare(options: ReadFixtureOptions = {}) {
  const api = fixtureReadsApi(options)
  const [judge, pass] = [vi.fn(api.judge), vi.fn(api.pass)]
  await renderInRouter(
    <AuthContext value={store('ada')}>
      <ReadPage
        target={{ share: true }}
        api={{ ...api, judge, pass }}
        checks={{
          decks: fixtureDecksApi({ decks: [] }),
          precons: { get: () => Promise.reject(new Error('no precon here')) },
        }}
        bulk={fixtureBulkReadsApi()}
      />
    </AuthContext>,
  )
  return { judge, pass }
}

const card = (name: string) => screen.findByRole('heading', { level: 2, name })
const tick = async (ms: number) => {
  await act(async () => {})
  await act(async () => {
    vi.advanceTimersByTime(ms)
  })
}

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => {
  vi.useRealTimers()
  window.localStorage.clear()
})

describe('the share', () => {
  it('goes card by card to its end, counting what was done before', async () => {
    const { judge, pass } = await renderShare({ shareDone: 7 })
    await card(FIRST)
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Your cards this week')
    const bar = screen.getByRole('progressbar', { name: 'Review progress' })
    expect(bar).toHaveAttribute('aria-valuetext', '7 of 10 reviewed')
    // Approving by wording alone is no reading: the share does not offer it.
    expect(screen.queryByRole('button', { name: /wording/i })).toBeNull()

    await tick(READ_DELAY_MS)
    fireEvent.click(screen.getByRole('button', { name: /^Reads right/ }))
    await card(SECOND)
    expect(bar).toHaveAttribute('aria-valuetext', '8 of 10 reviewed')

    // Not sure is no verdict, so it waits for nothing.
    fireEvent.keyDown(document.body, { key: 'n' })
    await card(THIRD)
    expect(pass).toHaveBeenCalledTimes(1)
    expect(judge).toHaveBeenCalledTimes(1)
    expect(screen.getByText(`${SECOND}: left to someone else. Next: ${THIRD}.`)).toBeInTheDocument()
    const list = screen.getByRole('navigation', { name: 'Cards to review', hidden: true })
    expect(list).toHaveTextContent('You left it to someone else')

    fireEvent.click(screen.getByRole('button', { name: /^Not sure/ }))
    const end = await screen.findByRole('heading', { level: 2, name: 'Your 10 cards are done. Thank you!' })
    expect(end.closest('[data-slot="empty-state"]')).toHaveTextContent('Monday, January 4')
    expect(screen.getByRole('link', { name: 'Read more cards' })).toHaveAttribute('href', '/review?all=true')
    expect(screen.getByRole('link', { name: 'Read cards in your decks' })).toHaveAttribute(
      'href',
      '/review?mine=true',
    )
  })

  it('stays at its end when it is opened again', async () => {
    await renderShare({ shareDone: 10, empty: true })
    await card('Your 10 cards are done. Thank you!')
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuetext', '10 of 10 reviewed')
  })

  it('says that no card waits when there was none to do', async () => {
    await renderShare({ empty: true })
    await card('Nothing to review')
    expect(screen.queryByText(/Thank you/)).toBeNull()
  })

  it('names the open list and leads to the others', async () => {
    await renderShare()
    await card(FIRST)
    const lists = within(screen.getByRole('navigation', { name: 'Lists of cards' })).getAllByRole('link')
    expect(lists.map((link) => [link.textContent, link.getAttribute('href')])).toEqual([
      ['Your week', '/review'],
      ['In your decks', '/review?mine=true'],
      ['Every card', '/review?all=true'],
    ])
    expect(lists.map((link) => link.getAttribute('aria-current'))).toEqual(['page', null, null])
  })

  it('keeps the card when a pass meets a changed draft', async () => {
    await renderShare({ stale: true })
    await card(FIRST)
    fireEvent.click(screen.getByRole('button', { name: /^Not sure/ }))
    expect(await screen.findByRole('button', { name: 'Load the new version' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: FIRST })).toBeInTheDocument()
  })
})

describe('what puzzles a reader', () => {
  it('goes with the pass, and only once something is written', async () => {
    const { pass, judge } = await renderShare()
    await card(FIRST)
    const { read_hash, oracle_id } = Object.values(READ_CARDS)[0]!
    fireEvent.click(screen.getByRole('button', { name: 'Say what puzzles you' }))
    const field = screen.getByRole('textbox', { name: /^What puzzles you/ })
    expect(field).toHaveFocus()
    const sends = screen.getByRole('button', { name: 'Send: not sure' })
    fireEvent.click(sends)
    expect(pass).not.toHaveBeenCalled()
    fireEvent.change(field, { target: { value: ' Once or each turn? ' } })
    fireEvent.click(sends)
    await card(SECOND)
    expect(pass.mock.calls).toEqual([[oracle_id, read_hash, 'Once or each turn?']])
    expect(judge).not.toHaveBeenCalled()
    // The next card starts without the note of the last.
    expect(screen.queryByRole('textbox')).toBeNull()
  })

  it.each([[[]], [['Any target?']], [['Any target?', 'Whose upkeep?']]])(
    'stands on the card of the next reader: %j',
    async (puzzled) => {
      const api = fixtureReadsApi()
      await renderInRouter(
        <ReadCardView
          api={{ ...api, get: async (id) => ({ ...(await api.get(id)), puzzled }) }}
          oracleId={Object.values(READ_CARDS)[0]!.oracle_id}
        />,
      )
      await card(FIRST)
      const said = [...document.querySelectorAll('[data-slot="read-puzzled"]')].map((one) => one.textContent)
      expect(said).toEqual(puzzled.map((note) => `Another reader was not sure: “${note}”`))
    },
  )
})

const share = (cards: number, rest: Partial<ReadShare> = {}): ReadShare => ({
  cards: Array.from({ length: cards }, () => READ_QUEUE.cards[0]!),
  done: 0,
  week: '2026-12-28',
  next: '2027-01-04',
  judging: 0,
  ...rest,
})

describe('the invitation', () => {
  it.each([
    [undefined, null, null],
    [share(0), null, null],
    [share(0, { done: 10 }), null, null],
    [share(0, { judging: 40 }), null, null],
    [share(7, { done: 3 }), null, { kind: 'waits', cards: 7 }],
    [share(7), '2026-12-28', { kind: 'away' }],
    [share(7, { away: true }), null, { kind: 'away' }],
    [share(10), '2026-12-21', { kind: 'waits', cards: 10 }],
  ])('case %#', (given, away, expected) => {
    expect(invitationOf(given, away)).toEqual(expected)
  })

  const invite = async (user: string | null, given: ReadShare) => {
    toReadClient.clear()
    const asked = vi.fn(async () => given)
    const putShareAway = vi.fn(() => Promise.reject(new Error('the server did not hear')))
    const view = await renderInRouter(
      <AuthContext value={store(user)}>
        <ShareInvite api={{ share: asked, putShareAway }} instead={<p>The old notice</p>} />
      </AuthContext>,
    )
    return { ...view, asked, putShareAway }
  }

  it('leads to the share, is put away for the week and comes back with the next share', async () => {
    const first = await invite('ada', share(10))
    expect(await screen.findByRole('link', { name: inviteWords(10) })).toHaveAttribute('href', '/review')
    fireEvent.click(screen.getByRole('button', { name: 'Put away until next week' }))
    expect(screen.queryByRole('link')).toBeNull()
    expect(screen.queryByText('The old notice')).toBeNull()
    expect(first.putShareAway.mock.calls).toEqual([['2026-12-28']])
    first.unmount()

    const second = await invite('ada', share(9))
    await waitFor(() => expect(screen.queryByText('The old notice')).toBeNull())
    expect(screen.queryByRole('link')).toBeNull()
    second.unmount()

    // Another account of this browser, and the next week.
    const third = await invite('bo', share(1))
    expect(await screen.findByRole('link', { name: inviteWords(1) })).toBeInTheDocument()
    third.unmount()
    await invite('ada', share(10, { week: '2027-01-04' }))
    expect(await screen.findByRole('link', { name: inviteWords(10) })).toBeInTheDocument()
  })

  it('asks nothing for a guest and says nothing while no card waits', async () => {
    const guest = await invite(null, share(10))
    expect(guest.asked).not.toHaveBeenCalled()
    expect(screen.getByText('The old notice')).toBeInTheDocument()
    guest.unmount()
    const { asked } = await invite('ada', share(0))
    await waitFor(() => expect(asked).toHaveBeenCalled())
    expect(screen.queryByRole('link')).toBeNull()
  })
})

it.each([
  ['2027-01-04', 'Monday, January 4'],
  ['2026-12-28', 'Monday, December 28'],
  ['soon', 'next week'],
])('the day of %s is %s', (next, words) => {
  expect(nextDay(next)).toBe(words)
})
