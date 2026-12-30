// Goal: a record of a question is drawn with every object the server only calls like an earlier one written out; /dev/asks waits for the records of questions in a development build, and answers "not found" in a production build.
import { createMemoryHistory, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, cleanup, render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

/** The real route tree, loaded fresh so the route sees the `import.meta.env.DEV` the test has set. */
async function visit(): Promise<void> {
  vi.resetModules()
  const { routeTree } = await import('@/routeTree.gen')
  const router = createRouter({ routeTree, history: createMemoryHistory({ initialEntries: ['/dev/asks'] }) })
  render(<RouterProvider router={router} />)
  await act(async () => {
    await router.load()
  })
}

afterEach(() => {
  cleanup()
  vi.unstubAllEnvs()
  delete document.documentElement.dataset.asks
})

describe('/dev/asks', () => {
  it('is ready for a record in a development build', async () => {
    await visit()
    await waitFor(() => expect(document.documentElement.dataset.asks).toBe('ready'), { timeout: 10_000 })
  }, 20_000)

  it('answers "not found" in a production build', async () => {
    vi.stubEnv('DEV', false)
    await visit()
    expect(await screen.findByText(/not found|no page/iu)).toBeInTheDocument()
    expect(document.documentElement.dataset.asks).toBeUndefined()
  }, 20_000)
})

describe('a recorded question', () => {
  it('writes out an object that is only like an earlier one', async () => {
    const { askGame } = await import('./DevAsks')
    const { buildFixture } = await import('./fixture')
    const { view } = buildFixture({ seats: 2, permanents: 2 })
    const [first, ...rest] = view.objects
    if (first === undefined) throw new Error('the fixture has objects')
    const alike = { id: 9999, like: first.id } as unknown as typeof first
    const state = { ...view, objects: [first, alike, ...rest] }
    const game = askGame(1, { decision: { player: 0, kind: { YesNo: { source: null } } } as never, state })
    expect(game.session.store.getState().objectsById[9999]).toEqual({ ...first, id: 9999 })
  })
})
