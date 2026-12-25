// Goal: the end screen offers the two or three strongest moments of the game in the order they happened, each a link that shows it in the replay, asks again while the server is still making the replay, and shows nothing at all when none comes.
import { cleanup, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeAll, describe, expect, it } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { listCache } from '@/net/listCache'
import type { MomentKind, ReplayMoment } from '@/protocol/generated'
import { fakeFetch, jsonResponse } from '@/test-utils/fakeFetch'
import { renderInRouter } from '@/test-utils/router'
import { loadFilm } from './dev/films'
import type { Film } from './dev/films'
import { bestMoments, EndMoments } from './EndMoments'

let film: Film
beforeAll(async () => {
  film = await loadFilm('long')
})
afterEach(() => {
  cleanup()
  listCache.clear()
})

const at = (kind: MomentKind, to: number, weight: number): ReplayMoment => ({
  kind,
  from: to,
  to,
  seat: 0,
  against: null,
  amount: null,
  card: null,
  on: null,
  weight,
})

describe('the best moments', () => {
  it.each<[string, ReplayMoment[], number[]]>([
    [
      'the three strongest in their order, without the end',
      [
        at('Swarm', 1, 30),
        at('Knockout', 5, 85),
        at('BigDraw', 7, 40),
        at('BigHit', 9, 60),
        at('End', 12, 100),
      ],
      [5, 7, 9],
    ],
    [
      'the two there are, without the end',
      [at('Swarm', 1, 30), at('BigHit', 9, 60), at('End', 12, 100)],
      [1, 9],
    ],
    ['one and the end', [at('BigHit', 9, 60), at('End', 12, 100)], [9, 12]],
    ['the end alone', [at('End', 12, 100)], [12]],
    ['none', [], []],
    ['none of a kind the page does not know', [at('Miracle' as MomentKind, 3, 90)], []],
  ])('are %s', (_, moments, want) => expect(bestMoments(moments).map((one) => one.to)).toEqual(want))
})

async function show(answers: (() => Response)[]) {
  const server = fakeFetch(() => (answers.shift() ?? (() => jsonResponse(404, { error: 'not_found' })))())
  const store = createAuthStore({
    api: offlineAccounts,
    initial: { status: 'signed-in', user: { id: 'ada', username: 'ada', is_admin: false } },
  })
  await renderInRouter(
    <AuthContext.Provider value={store}>
      <EndMoments
        game="g1"
        teams={null}
        nameOf={(seat) => film.head.names[seat] ?? ''}
        fetch={server.fetch}
        tries={[1, 1]}
      />
    </AuthContext.Provider>,
  )
  return server
}

describe('the end screen', () => {
  it('links each to its place in the replay once the server has made it', async () => {
    const none = () => jsonResponse(404, { error: 'not_found' })
    const server = await show([none, none, () => jsonResponse(200, film.head)])
    await screen.findByRole('list', { name: 'Best moments of this game' })
    expect(server.calls).toHaveLength(3)
    const links = screen.getAllByRole('link')
    expect(links.map((link) => link.getAttribute('href'))).toEqual(
      bestMoments(film.head.moments).map(({ to }) => `/replay/g1?step=${to + 1}&play=moment`),
    )
    expect(links[0]).toHaveTextContent('Ada lives at 1, watch it')
  })

  it('stays empty when none comes', async () => {
    const server = await show([])
    await waitFor(() => expect(screen.queryByRole('status')).toBeNull())
    expect(server.calls).toHaveLength(3)
    expect(screen.queryByRole('list')).toBeNull()
  })
})
