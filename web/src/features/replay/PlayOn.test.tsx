// Goal: a replay is played on from the step on the table: one press against bots, a friend's seat stays open for the link, the level goes along, a step it cannot go on from says why and leads back, a refused start says the server's reason, a failed question can be asked again, and an answer the page cannot read offers nothing.
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { arrived, readiesOnArrival, startsOnArrival } from '@/lib/startOnArrival'
import { readPlayOnOffer } from '@/net/playOn'
import type { PlayOnOffer } from '@/protocol/generated'
import { fakeFetch, jsonResponse } from '@/test-utils/fakeFetch'
import type { FetchCall } from '@/test-utils/fakeFetch'
import { renderInRouter } from '@/test-utils/router'
import { PlayOnDialog, usePlayOnOffer } from './PlayOn'

const seat = (at: number, name: string, bot = false, until = 100) => ({ seat: at, name, bot, until })
const OFFER: PlayOnOffer = {
  seat: 1,
  until: 60,
  why: 'The rules have changed.',
  level: 'hard',
  seats: [seat(0, 'Ada'), seat(1, 'Bo'), seat(2, 'Cy', false, 20), seat(3, 'Bot 3', true)],
}

const auth = () => createAuthStore({ api: offlineAccounts, initial: { status: 'signed-out', user: null } })

afterEach(() => arrived('g2'))

type Answer = (call: FetchCall) => Response | Promise<Response>
const answers: Answer = ({ init }) =>
  jsonResponse(200, init?.method === 'POST' ? { game: 'g2', seat: 1, here: [], started: false } : OFFER)

function Page({
  step,
  fetch,
  onStep,
}: {
  step: number
  fetch: ReturnType<typeof fakeFetch>['fetch']
  onStep: (to: number) => void
}) {
  const { load, again } = usePlayOnOffer('g1', true, fetch)
  return (
    <PlayOnDialog
      game="g1"
      step={step}
      turn={7}
      open
      onOpenChange={() => {}}
      load={load}
      again={again}
      onStep={onStep}
      fetch={fetch}
    />
  )
}

async function open(step: number, answer: Answer = answers) {
  const server = fakeFetch(answer)
  const onStep = vi.fn<(to: number) => void>()
  const view = await renderInRouter(
    <AuthContext.Provider value={auth()}>
      <Page step={step} fetch={server.fetch} onStep={onStep} />
    </AuthContext.Provider>,
  )
  const sent = () => {
    const post = server.calls.find((call) => call.init?.method === 'POST')
    return post === undefined ? null : (JSON.parse(String(post.init?.body)) as unknown)
  }
  return { ...view, server, onStep, sent, user: userEvent.setup() }
}

describe('playing on', () => {
  it('starts against bots in one press', async () => {
    const { user, sent, server, router } = await open(12)
    expect(await screen.findByText('Play on from turn 7')).toBeInTheDocument()
    await user.click(await screen.findByRole('button', { name: 'Play' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/game/g2'))
    expect(sent()).toEqual({ step: 12, friends: [], level: 'hard' })
    expect(server.calls.every((call) => call.init?.credentials === 'include')).toBe(true)
    expect(readiesOnArrival('g2')).toBe(true)
  })

  it('keeps a seat open for a friend and shows the lobby with its link', async () => {
    const { user, sent, router } = await open(12)
    const ada = await screen.findByRole('group', { name: 'Who plays Ada' })
    await user.click(within(ada).getByRole('button', { name: 'Friend' }))
    await user.selectOptions(screen.getByLabelText('Bots play'), 'easy')
    await user.click(screen.getByRole('button', { name: 'Invite a friend' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/game/g2'))
    expect(sent()).toEqual({ step: 12, friends: [0], level: 'easy' })
    expect(readiesOnArrival('g2') || startsOnArrival('g2')).toBe(false)
  })

  it('offers a friend no seat a bot had or that was out of the game', async () => {
    await open(30)
    expect(await screen.findByRole('group', { name: 'Who plays Ada' })).toBeInTheDocument()
    expect(screen.getAllByRole('group')).toHaveLength(1)
    expect(screen.getByText('Out of the game')).toBeInTheDocument()
  })

  it('says why not from a later step and leads to the last one it can', async () => {
    const { user, onStep } = await open(60)
    expect(await screen.findByText(OFFER.why)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Play' })).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Go to the last step you can play from' }))
    expect(onStep.mock.calls).toEqual([[59]])
  })

  it('leads nowhere when no step can be played on', async () => {
    await open(0, () => jsonResponse(200, { ...OFFER, until: 0 }))
    expect(await screen.findByText(OFFER.why)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /last step/ })).toBeNull()
  })

  it('says why the start was refused and can be pressed again', async () => {
    const { user, router } = await open(12, (call) =>
      call.init?.method === 'POST'
        ? jsonResponse(429, { error: 'slow', message: 'Wait a minute.' })
        : answers(call),
    )
    await user.click(await screen.findByRole('button', { name: 'Play' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Wait a minute.')
    expect(router.state.location.pathname).not.toBe('/game/g2')
    expect(screen.getByRole('button', { name: 'Play' })).toBeEnabled()
  })

  it('asks again after a failure', async () => {
    let asked = 0
    const { user } = await open(12, (call) => ((asked += 1) === 1 ? jsonResponse(500, {}) : answers(call)))
    await user.click(await screen.findByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('button', { name: 'Play' })).toBeInTheDocument()
  })
})

describe('the offer', () => {
  it.each([
    ['nothing', null],
    ['a level nobody knows', { ...OFFER, level: 'godlike' }],
    ['a step below none', { ...OFFER, until: -1 }],
    ['no reason', { ...OFFER, why: undefined }],
    ['a seat without a name', { ...OFFER, seats: [{ seat: 0, bot: true, until: 1 }] }],
  ])('is not read from %s', (_, body) => {
    expect(readPlayOnOffer(body)).toBeNull()
  })
})
