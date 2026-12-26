// Goal: /dev/games reads its view from the address (shrugging off nonsense), serves the real My games page over one game of every kind or three hundred, shows an empty list, a wait and a failed list, and answers "not found" with no fixture in a production build.
import { createMemoryHistory, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, cleanup, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { FIXTURE_GAMES, GAMES_FIXTURE_MARKER, manyGames } from './fixture'
import { DEV_VIEWS, parseDevGamesSearch } from './gamesSearch'

/** The real route tree, loaded fresh so the route sees the `import.meta.env.DEV` the test has set. */
async function visit(url: string) {
  vi.resetModules()
  const { routeTree } = await import('@/routeTree.gen')
  const router = createRouter({ routeTree, history: createMemoryHistory({ initialEntries: [url] }) })
  render(<RouterProvider router={router} />)
  await act(async () => {
    await router.load()
  })
  return router
}

afterEach(() => {
  cleanup()
  vi.unstubAllEnvs()
})

describe('parseDevGamesSearch', () => {
  it.each([
    [{}, 'list'],
    [{ view: 'many' }, 'many'],
    [{ view: 'nonsense' }, 'list'],
    [{ view: 3 }, 'list'],
  ])('reads %j as the %s view', (search, view) => {
    expect(parseDevGamesSearch(search).view).toBe(view)
  })

  it('knows every view the route draws', () => {
    expect(DEV_VIEWS).toEqual(['list', 'many', 'empty', 'loading', 'error'])
  })
})

describe('/dev/games', () => {
  it('holds a game of every state, each id once however many', () => {
    expect(new Set(FIXTURE_GAMES.map((game) => game.status)).size).toBe(4)
    expect(new Set(manyGames(300).map((game) => game.game)).size).toBe(300)
  })

  it('draws the real page over one game of every kind', async () => {
    await visit('/dev/games')
    await screen.findByRole('region', { name: 'Your games' })
    expect(document.querySelectorAll('[data-game]')).toHaveLength(FIXTURE_GAMES.length)
    expect(document.querySelector(`[data-fixture="${GAMES_FIXTURE_MARKER}"]`)).not.toBeNull()
  })

  it.each([
    ['empty', 'You have no games yet'],
    ['loading', 'Loading your games…'],
    ['error', 'Could not load your games'],
  ])('draws the %s view', async (view, words) => {
    await visit(`/dev/games?view=${view}`)
    expect(await screen.findByText(words)).toBeInTheDocument()
  })
})

describe('/dev/games in a production build', () => {
  it('answers not found and draws no fixture', async () => {
    vi.stubEnv('DEV', false)
    await visit('/dev/games')
    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument()
    expect(document.querySelector('[data-fixture]')).toBeNull()
  })
})
