// Goal: the replay page loads a finished game and walks it with first, back, play, forward and last, plays on by itself one step every PLAY_STEP_MS until the end, loads the view of any seat it is turned to, or of the table without hands (once, with a word while it loads or when it fails), sends the session cookie, never offers an action at the table, says whose turn and step it is in the strip with no wait on any layout, and says why when there is no replay or no connection.
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { EventBatch, Replay } from '@/protocol/generated'
import { jsonResponse, fakeFetch } from '@/test-utils/fakeFetch'
import type { FetchCall } from '@/test-utils/fakeFetch'
import { renderInRouter } from '@/test-utils/router'
import { TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { lobbyStart } from '@/test-utils/transcripts'
import { bannerText, STEP_LABEL } from '@/features/table/turnText'
import { commanderReplay, duelReplay } from './dev/fixture'
import { createCursor } from './replayModel'
import { ReplayPage } from './ReplayPage'
import { PLAY_STEP_MS } from './usePlayback'

const steps: EventBatch[] = lobbyStart.messages.flatMap((message) =>
  message.type === 'Events' ? [message] : [],
)
const replay: Replay = {
  seat: 0,
  viewer: 0,
  names: ['Ann', 'Bo'],
  result: null,
  total: steps.length,
  first: 0,
  steps,
}
const GAME = '8f2c1a52-31de-4c77-9a35-0d1d3f6a7b10'

afterEach(() => {
  vi.useRealTimers()
})

async function open(
  answer: (call: FetchCall) => Response | Promise<Response> = () => jsonResponse(200, replay),
) {
  const server = fakeFetch(answer)
  await renderInRouter(<ReplayPage game={GAME} fetch={server.fetch} options={{ viewport: TEST_VIEWPORT }} />)
  return server
}

const at = () => screen.getByText(/^\d+ \/ \d+$/).textContent
/** The requests for steps: all but the ones for the head and for playing on. */
const stepCalls = (calls: readonly FetchCall[]) =>
  calls.map((call) => call.url).filter((url) => !/\/(?:head|play-on)$/.test(url))
const button = (name: string) => screen.getByRole('button', { name })

describe('the replay page', () => {
  it('loads the game with the cookie and starts at the first step from the account’s own seat', async () => {
    const server = await open()
    expect(await screen.findByRole('toolbar', { name: 'Replay' })).toBeInTheDocument()
    expect(server.calls[0]?.url).toBe(`/api/games/${GAME}/replay`)
    expect(server.calls[0]?.init?.credentials).toBe('include')
    expect(at()).toBe(`1 / ${steps.length}`)
    expect(screen.getByLabelText('Seen from')).toHaveValue('0')
    expect(screen.getByRole('option', { name: 'Seen from Ann (you)' })).toBeInTheDocument()
  })

  it('steps forward, back, to the end and to the start', async () => {
    await open()
    await screen.findByRole('toolbar', { name: 'Replay' })
    expect(button('First step')).toBeDisabled()
    fireEvent.click(button('Step forward'))
    fireEvent.click(button('Step forward'))
    expect(at()).toBe(`3 / ${steps.length}`)
    fireEvent.click(button('Step back'))
    expect(at()).toBe(`2 / ${steps.length}`)
    fireEvent.click(button('Last step'))
    expect(at()).toBe(`${steps.length} / ${steps.length}`)
    expect(button('Step forward')).toBeDisabled()
    expect(button('Play')).toBeDisabled()
    fireEvent.click(button('First step'))
    expect(at()).toBe(`1 / ${steps.length}`)
  })

  it('plays one step at a time and pauses', async () => {
    await open()
    await screen.findByRole('toolbar', { name: 'Replay' })
    vi.useFakeTimers()
    fireEvent.click(button('Play'))
    for (let n = 0; n < 3; n += 1) act(() => vi.advanceTimersByTime(PLAY_STEP_MS))
    expect(at()).toBe(`4 / ${steps.length}`)
    fireEvent.click(button('Pause'))
    act(() => vi.advanceTimersByTime(PLAY_STEP_MS * 3))
    expect(at()).toBe(`4 / ${steps.length}`)
  })

  /** A server that answers the replay in pages of `size` steps, page `hold` only once `release` is called. */
  function pagedServer(size: number, hold = -1) {
    let release = () => {}
    const held = new Promise<void>((done) => {
      release = done
    })
    const answer = async ({ url }: FetchCall) => {
      const query = new URL(url, 'http://test.invalid').searchParams
      const page = Number(query.get('page') ?? 0)
      const viewer = Number(query.get('seat') ?? 0)
      if (page === hold) await held
      const part = steps.slice(page * size, (page + 1) * size)
      return jsonResponse(200, { ...replay, viewer, first: page * size, steps: part })
    }
    return { answer, release }
  }

  it('shows the first page at once and loads the others in order behind it', async () => {
    const { answer, release } = pagedServer(2, 1)
    const server = await open(answer)
    await screen.findByRole('toolbar', { name: 'Replay' })
    expect(at()).toBe(`1 / ${steps.length}`)
    fireEvent.click(button('Last step'))
    expect(at()).toBe(`${steps.length} / ${steps.length}`)
    expect(screen.getByText('Loading steps…')).toBeInTheDocument()
    release()
    await waitFor(() => expect(screen.queryByText('Loading steps…')).toBeNull())
    const pages = Math.ceil(steps.length / 2)
    expect(stepCalls(server.calls)).toEqual([
      `/api/games/${GAME}/replay`,
      ...Array.from({ length: pages - 1 }, (_, page) => `/api/games/${GAME}/replay?seat=0&page=${page + 1}`),
    ])
  })

  it('plays on to a step once it has loaded', async () => {
    const { answer, release } = pagedServer(2, 1)
    await open(answer)
    await screen.findByRole('toolbar', { name: 'Replay' })
    vi.useFakeTimers()
    fireEvent.click(button('Play'))
    for (let n = 0; n < 3; n += 1) act(() => vi.advanceTimersByTime(PLAY_STEP_MS))
    expect(at()).toBe('2 / ' + steps.length)
    vi.useRealTimers()
    release()
    await waitFor(() => expect(at()).not.toBe('2 / ' + steps.length), { timeout: PLAY_STEP_MS * 3 })
  })

  it('says when later steps did not load and loads them on Try again', async () => {
    let fail = true
    const { answer } = pagedServer(2)
    await open((call) =>
      fail && call.url.includes('page=2')
        ? jsonResponse(500, { error: 'internal', message: 'x' })
        : answer(call),
    )
    await screen.findByRole('toolbar', { name: 'Replay' })
    expect(await screen.findByText('Some steps did not load.')).toBeInTheDocument()
    fail = false
    fireEvent.click(button('Try again'))
    await waitFor(() => expect(screen.queryByText('Some steps did not load.')).toBeNull())
    fireEvent.click(button('Last step'))
    expect(screen.queryByText('Loading steps…')).toBeNull()
  })

  it('loads another seat’s view once when chosen, keeps the step, and comes back without asking again', async () => {
    let release = () => {}
    const held = new Promise<void>((done) => {
      release = done
    })
    const server = await open(async ({ url }) => {
      if (!url.endsWith('?seat=1')) return jsonResponse(200, replay)
      await held
      return jsonResponse(200, { ...replay, viewer: 1 })
    })
    await screen.findByRole('toolbar', { name: 'Replay' })
    fireEvent.click(button('Step forward'))
    fireEvent.change(screen.getByLabelText('Seen from'), { target: { value: '1' } })
    expect(screen.getByLabelText('Seen from')).toHaveValue('1')
    expect(await screen.findByText('Loading Bo’s view…')).toBeInTheDocument()
    release()
    await waitFor(() => expect(screen.queryByText('Loading Bo’s view…')).toBeNull())
    expect(stepCalls(server.calls)).toEqual([`/api/games/${GAME}/replay`, `/api/games/${GAME}/replay?seat=1`])
    expect(at()).toBe(`2 / ${steps.length}`)
    fireEvent.change(screen.getByLabelText('Seen from'), { target: { value: '0' } })
    fireEvent.change(screen.getByLabelText('Seen from'), { target: { value: '1' } })
    expect(screen.getByLabelText('Seen from')).toHaveValue('1')
    expect(stepCalls(server.calls)).toHaveLength(2)
  })

  it('loads the table without hands, the viewer after the last seat, under its own name', async () => {
    const table = replay.names.length
    const { answer } = pagedServer(2)
    const server = await open((call) =>
      answer({ ...call, url: call.url.replace('seat=table', `seat=${table}`) }),
    )
    await screen.findByRole('toolbar', { name: 'Replay' })
    fireEvent.click(button('Last step'))
    fireEvent.change(screen.getByLabelText('Seen from'), { target: { value: String(table) } })
    expect(screen.getByLabelText('Seen from')).toHaveDisplayValue('Hands hidden')
    const asked = () => stepCalls(server.calls).filter((url) => url.includes('seat=table'))
    const pages = Math.ceil(steps.length / 2)
    await waitFor(() => expect(asked()).toHaveLength(pages))
    expect(stepCalls(server.calls).some((url) => url.includes(`seat=${table}`))).toBe(false)
  })

  it('says when a seat’s view did not load and tries again', async () => {
    let fail = true
    const server = await open(({ url }) =>
      url.endsWith('?seat=1')
        ? fail
          ? jsonResponse(500, { error: 'internal', message: 'x' })
          : jsonResponse(200, { ...replay, viewer: 1 })
        : jsonResponse(200, replay),
    )
    await screen.findByRole('toolbar', { name: 'Replay' })
    fireEvent.change(screen.getByLabelText('Seen from'), { target: { value: '1' } })
    expect(await screen.findByText('Bo’s view did not load.')).toBeInTheDocument()
    fail = false
    fireEvent.click(button('Try again'))
    await waitFor(() => expect(screen.queryByText('Bo’s view did not load.')).toBeNull())
    expect(stepCalls(server.calls)).toHaveLength(3)
    expect(screen.getByLabelText('Seen from')).toHaveValue('1')
  })

  const PHONE = { width: 390, height: 844 }
  const strips = [duelReplay, commanderReplay].flatMap((make) =>
    [TEST_VIEWPORT, PHONE].flatMap((viewport) => {
      const game = make()
      return [0, 1].flatMap((seat) =>
        [0, 2, game.steps.length - 1].map((start) => ({ game, viewport, seat, start })),
      )
    }),
  )

  it.each(strips)(
    'says whose turn and step it is, never a wait ($game.names.length seats, $viewport.width px, seat $seat, step $start)',
    async ({ game, viewport, seat, start }) => {
      const server = fakeFetch(() => jsonResponse(200, game))
      await renderInRouter(
        <ReplayPage game={GAME} fetch={server.fetch} options={{ viewport }} start={start} />,
      )
      await screen.findByRole('toolbar', { name: 'Replay' })
      fireEvent.change(screen.getByLabelText('Seen from'), { target: { value: String(seat) } })
      const view = createCursor(game.steps)?.(start).view
      if (view === undefined) throw new Error('no first step')
      const line = document.querySelector('[data-slot="waiting-line"]')
      const want =
        view.stage === 'Turns'
          ? `${game.names[view.turn.active]}'s turn · ${STEP_LABEL[view.turn.step]}`
          : bannerText({ stage: view.stage, turn: 0, round: 0, active: 0, step: 'Untap' }, () => '')
      expect(line?.textContent).toBe(want)
      expect(document.querySelector('[data-slot="waiting-mark"]')).toBeNull()
      expect(document.querySelector('[data-region="shared"]')?.textContent).not.toMatch(/waiting/i)
    },
  )

  it.each([
    [() => jsonResponse(404, { error: 'not_found', message: 'no such resource' }), 'No replay for this game'],
    [() => jsonResponse(401, { error: 'unauthenticated', message: 'sign in' }), 'Sign in to watch replays'],
    [() => jsonResponse(500, { error: 'internal', message: 'x' }), 'The replay could not be loaded'],
    [() => jsonResponse(200, { names: [], steps: [] }), 'The replay could not be loaded'],
    [() => Promise.reject(new TypeError('offline')), 'The replay could not be loaded'],
  ])('says why there is nothing to show (%#)', async (answer, title) => {
    await open(answer)
    expect(await screen.findByRole('heading', { name: title })).toBeInTheDocument()
  })
})
