// Goal: the stats pages over the made-up circle: every state of the account says what is there and what to do (no games, bots alone, a few games, a failed and a slow read, a page nobody may see), a card opens its player and a row the two of them, people, bots and Delves never share a number, a friend's wins stand on no page but the ones about the two, the head-to-head changes either side in place, a pair without games says so, and signing in comes first.
import { createMemoryHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router'
import { Outlet, RouterProvider } from '@tanstack/react-router'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { listCache } from '@/net/listCache'
import { StatsError } from '@/net/stats'
import type { StatsApi } from '@/net/stats'
import { CirclePage } from './CirclePage'
import { FIXTURE_NOW, fixtureApi } from './dev/fixture'
import { PlayerPage } from './PlayerPage'
import { VersusPage } from './VersusPage'

const clock = (): number => FIXTURE_NOW

afterEach(() => {
  cleanup()
  listCache.clear()
})

async function open(url: string, api: StatsApi = fixtureApi(), signedIn = true) {
  const root = createRootRoute({ component: Outlet })
  const at = (path: string, component: () => React.ReactNode) =>
    createRoute({ getParentRoute: () => root, path, component })
  const player = createRoute({
    getParentRoute: () => root,
    path: '/stats/$playerId',
    validateSearch: (search: Record<string, unknown>) => ({ games: search.games as 'bots' | undefined }),
    component: function Player() {
      const { playerId } = player.useParams()
      const { games } = player.useSearch()
      return <PlayerPage user={playerId} kind={games} api={api} />
    },
  })
  const versus = createRoute({
    getParentRoute: () => root,
    path: '/stats/$playerId/vs/$otherId',
    component: function Versus() {
      const { playerId, otherId } = versus.useParams()
      return <VersusPage user={playerId} other={otherId} api={api} clock={clock} />
    },
  })
  const router = createRouter({
    routeTree: root.addChildren([
      at('/stats', () => <CirclePage api={api} clock={clock} />),
      player,
      versus,
      at('/login', () => <p>The sign-in page</p>),
      at('/replay/$gameId', () => <p>The replay</p>),
    ]),
    history: createMemoryHistory({ initialEntries: [url] }),
  })
  const store = createAuthStore({
    api: offlineAccounts,
    initial: signedIn
      ? { status: 'signed-in', user: { id: 'ada', username: 'ada', is_admin: false } }
      : { status: 'signed-out', user: null },
  })
  render(
    <AuthContext.Provider value={store}>
      <RouterProvider router={router as never} />
    </AuthContext.Provider>,
  )
  await router.load()
  return router
}
const heading = (name: string | RegExp) => screen.findByRole('heading', { name })
const section = (name: string | RegExp) => within(screen.getByRole('region', { name }))

describe('the circle', () => {
  it('tells the last game, everybody’s way to play, the viewer’s rivals and the records', async () => {
    await open('/stats')
    await heading('Stats')
    expect(section(/won after 39 turns/).getByRole('list', { name: 'Awards of this game' })).toBeVisible()
    const cards = section('How everybody plays')
    expect(cards.getAllByRole('article')).toHaveLength(6)
    expect(cards.getByText('Always Says No')).toBeInTheDocument()
    const rivals = section('You against…')
    expect(rivals.getAllByRole('listitem')).toHaveLength(5)
    const hardest = rivals.getByRole('link', { name: /beats you the most/ })
    expect(hardest).toHaveTextContent('dariobeats you the mostwon 6 of your 12 games')
    expect(rivals.getByRole('link', { name: /cleo/ })).toHaveTextContent('22 games together')
    expect(screen.getByRole('table', { name: /Damage a game/ })).toBeVisible()
  })

  it('puts nobody’s wins on a card', async () => {
    await open('/stats')
    await heading('How everybody plays')
    for (const card of screen.getAllByRole('article')) expect(card).not.toHaveTextContent(/\bw[io]n/i)
  })

  it('opens a player from the card and the two from the row', async () => {
    const router = await open('/stats')
    fireEvent.click(await screen.findByRole('link', { name: 'cleo' }))
    await heading('How cleo plays')
    expect(router.state.location.pathname).toBe('/stats/cleo')
    fireEvent.click(screen.getByRole('link', { name: 'Stats' }))
    fireEvent.click(await screen.findByRole('link', { name: /beats you the most/ }))
    await heading('ada against dario')
  })

  it('opens any two against each other', async () => {
    await open('/stats')
    fireEvent.click(await screen.findByRole('link', { name: 'Compare any two players' }))
    await heading('bela against cleo')
    cleanup()
    listCache.clear()
    await open('/stats', fixtureApi('few'))
    await heading('How everybody plays')
    expect(screen.queryByRole('link', { name: 'Compare any two players' })).toBeNull()
  })

  it('keeps most records behind a button that says how many there are', async () => {
    await open('/stats')
    await heading('Records')
    const records = () => section('Records').getAllByRole('link').length
    expect(records()).toBe(6)
    const button = screen.getByRole('button', { name: 'Show all 15 records' })
    expect(button).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(button)
    expect(records()).toBe(15)
    fireEvent.click(screen.getByRole('button', { name: 'Show fewer records' }))
    expect(records()).toBe(6)
  })
})

describe('the best moments', () => {
  it('each tell what happened, with whom and when, and open where the replay shows it', async () => {
    const router = await open('/stats/ada')
    await heading('Your best moments')
    const links = await screen.findAllByRole('link', { name: /Watch the moment/ })
    expect(links).toHaveLength(6)
    expect(links[0]).toHaveTextContent(
      /Craterhoof Behemoth hits \w+ for 31With bela, cleo and dario, on 14 Oct 2026/,
    )
    fireEvent.click(links[0] as HTMLElement)
    await screen.findByText('The replay')
    expect(router.state.location.search).toEqual({ step: 43, play: 'moment' })
  })

  it.each([
    ['fail to load', () => Promise.reject(new Error('gone'))],
    ['are none', () => Promise.resolve({ moments: [] })],
  ])('leave the page as it is where they %s', async (_, moments) => {
    await open('/stats/cleo', { ...fixtureApi(), moments })
    await heading('How cleo plays')
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Best moments' })).toBeNull())
    expect(screen.getByRole('heading', { name: 'In a usual game' })).toBeInTheDocument()
  })
})

describe('the states', () => {
  it.each([
    ['none', 'No finished games yet', false],
    ['bots', 'No games with friends yet', true],
  ] as const)('%s: says what will be here and how to start', async (state, title, bots) => {
    await open('/stats', fixtureApi(state))
    await heading(title)
    expect(screen.getByRole('link', { name: 'Create a game' })).toHaveAttribute('href', '/new')
    expect(screen.queryByRole('link', { name: 'See how you play against bots' }) !== null).toBe(bots)
    expect(screen.queryByRole('heading', { name: 'Records' })).toBeNull()
  })

  it('few: gives no title and no style yet, and says when', async () => {
    await open('/stats', fixtureApi('few'))
    await heading('How everybody plays')
    expect(screen.getAllByText('New at the Table')).toHaveLength(2)
    expect(screen.getByText('After 3 more games this says how you play.')).toBeInTheDocument()
    expect(screen.queryByText('beats you the most')).toBeNull()
    cleanup()
    listCache.clear()
    await open('/stats/bela', fixtureApi('few'))
    await heading('How bela plays')
    expect(section('How bela plays').getByText('This shows from 5 games on. 2 games so far.')).toBeVisible()
  })

  it('error: says so and reads again on request', async () => {
    const api = fixtureApi()
    const everybody = vi
      .fn(api.everybody)
      .mockRejectedValueOnce(new StatsError('Could not reach the server.', 0))
    await open('/stats', { ...api, everybody })
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not reach the server.')
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }))
    await heading('How everybody plays')
    expect(everybody).toHaveBeenCalledTimes(2)
  })

  it('loading: tells a screen reader', async () => {
    await open('/stats', fixtureApi('loading'))
    expect(await screen.findByRole('status')).toHaveTextContent('Loading the stats…')
  })

  it.each(['/stats/zed', '/stats/ada/vs/zed', '/stats/ada/vs/ada'])(
    '%s: somebody hidden and somebody unknown read the same',
    async (url) => {
      await open(url)
      await heading('No stats to see here')
      expect(screen.queryByText(/hid(es|den)/)).toBeNull()
    },
  )

  it.each(['/stats', '/stats/bela', '/stats/ada/vs/bela'])('%s: signing in comes first', async (url) => {
    const everybody = vi.fn(fixtureApi().everybody)
    const router = await open(url, { ...fixtureApi(), everybody }, false)
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(router.state.location.search).toEqual({ next: url })
    expect(everybody).not.toHaveBeenCalled()
  })

  it('says how many games are still being counted', async () => {
    const api = fixtureApi()
    await open('/stats', {
      ...api,
      everybody: async () => {
        const { circle, players } = await api.everybody()
        return { circle, players: players.map((stats) => ({ ...stats, waiting: 2 })) }
      },
    })
    expect(await screen.findByText('2 more games are still being counted.')).toBeVisible()
  })
})

describe('a player', () => {
  it('shows a friend’s games without their wins, and the viewer’s own with them', async () => {
    await open('/stats/cleo')
    await heading('How cleo plays')
    expect(document.body).not.toHaveTextContent(/2 of 22/)
    expect(section('Games').getByText('22 games', { selector: '.font-semibold' })).toBeVisible()
    cleanup()
    await open('/stats/ada')
    await heading('How you play')
    expect(section('Your games').getByText('24 of 40 games')).toBeVisible()
  })

  it('says each style in words beside its scale', async () => {
    await open('/stats/bela')
    await heading('How bela plays')
    const styles = section('How bela plays').getAllByRole('listitem')
    expect(styles).toHaveLength(5)
    for (const style of styles)
      expect(style).toHaveTextContent(
        /(Clearly: |A little: ).*(Sure|Fairly sure|A first guess), 31 games|In the middle, 31 games/,
      )
  })

  it('reads bots and Delves apart, with nothing about friends', async () => {
    const api = fixtureApi()
    const player = vi.fn(api.player)
    await open('/stats/ada', { ...api, player })
    await heading('How you play')
    const kinds = within(screen.getByRole('navigation', { name: 'Which games' }))
    expect(kinds.getAllByRole('link').map((link) => link.textContent)).toEqual([
      'People40',
      'Bots23',
      'Delves6',
    ])
    expect(kinds.getByRole('link', { name: /People/ })).toHaveAttribute('aria-current', 'page')
    fireEvent.click(kinds.getByRole('link', { name: /Bots/ }))
    await waitFor(() => expect(player).toHaveBeenCalledWith('ada', 'bots'))
    await waitFor(() => expect(section('Your games').getByText('11 of 23 games')).toBeVisible())
    expect(screen.queryByRole('heading', { name: 'You against…' })).toBeNull()
  })

  it('offers no choice of games to who has one kind', async () => {
    await open('/stats/falk')
    await heading('How falk plays')
    expect(screen.queryByRole('navigation', { name: 'Which games' })).toBeNull()
  })
})

describe('two against each other', () => {
  it('says the numbers of both as a table, and who won what in a sentence', async () => {
    await open('/stats/ada/vs/bela')
    expect(await screen.findByText('31 games together: ada won 19, bela won 6, neither won 6.')).toBeVisible()
    const row = screen.getByRole('row', { name: /Games won/ })
    expect(
      within(row)
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual(['19', '6'])
    expect(section('Their last games').getAllByRole('link')).toHaveLength(5)
  })

  it('changes either side in place and never offers the same player twice', async () => {
    const router = await open('/stats/ada/vs/bela')
    const second = await screen.findByRole('combobox', { name: 'Second player' })
    expect(within(second).queryByRole('option', { name: 'ada' })).toBeNull()
    fireEvent.change(second, { target: { value: 'dario' } })
    await heading('ada against dario')
    fireEvent.change(screen.getByRole('combobox', { name: 'First player' }), { target: { value: 'cleo' } })
    await heading('cleo against dario')
    expect(router.history.length).toBe(1)
  })

  it('says so when they have not played together, and when it is too early to tell', async () => {
    const api = fixtureApi()
    await open('/stats/ada/vs/falk')
    expect(await screen.findByText(/Only 2 games so far/)).toBeVisible()
    cleanup()
    listCache.clear()
    await open('/stats/enid/vs/falk', { ...api, between: () => Promise.reject(new StatsError('gone', 404)) })
    expect(await screen.findByText('These two have not finished a game together yet.')).toBeVisible()
  })

  it('keeps the choice of players when their games could not be read', async () => {
    await open('/stats/ada/vs/bela', {
      ...fixtureApi(),
      between: () => Promise.reject(new StatsError('The server answered with HTTP 500.', 500)),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('HTTP 500')
    expect(screen.getByRole('combobox', { name: 'Second player' })).toBeEnabled()
  })
})
