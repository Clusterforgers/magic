// Goal: /dev/asks waits for the records of questions in a development build, and answers "not found" in a production build.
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
