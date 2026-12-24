// Goal: /dev/table serves the real table over the fixture in development, reads seats, mode and focus from the address (and shrugs off nonsense), and answers "not found" with no fixture when the build is a production one.
import { createMemoryHistory, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, cleanup, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { must } from '@/test-utils/batches'
import { flushFakeClock, installFakeClock, settle } from '@/test-utils/fakeClock'
import { scaled } from '@/test-utils/loadFactor'
import { maybePrimaryButton, primaryButton } from '@/test-utils/passControls'
import { openStops } from '@/test-utils/stopsPanel'
import { TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { FIRST_MOVE_MS } from './dev/DevFxControls'
import { FIXTURE_MARKER } from './dev/fixture'
import { DEV_FX } from './devSearch'

const BY_HAND_WORDS = /^Apply .+'s text by hand, then continue\.$/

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

const panels = (): number[] =>
  [...document.querySelectorAll('[data-seat]')].map((element) => Number(element.getAttribute('data-seat')))

// A table laid out for a desktop: the side column and the whole dock, whatever size the test window has.
const window0 = { width: window.innerWidth, height: window.innerHeight }

beforeEach(() => {
  window.innerWidth = TEST_VIEWPORT.width
  window.innerHeight = TEST_VIEWPORT.height
})

afterEach(() => {
  cleanup()
  vi.unstubAllEnvs()
  window.innerWidth = window0.width
  window.innerHeight = window0.height
})

describe('/dev/table in development', () => {
  it('shows a four-seat grid table when the address says nothing', async () => {
    await visit('/dev/table')
    // The first visit pays for importing the whole route tree again, which can pass 1 s under a loaded runner.
    await screen.findByRole('region', { name: 'Game table' }, { timeout: scaled(8000) })
    expect(panels()).toEqual([1, 2, 3, 0])
    expect(document.querySelector('[data-layout]')).toHaveAttribute('data-layout', 'grid')
    expect(document.querySelector(`[data-fixture="${FIXTURE_MARKER}"]`)).not.toBeNull()
  }, 10_000)

  it.each([
    ['?seats=2', 'grid', [1, 0]],
    ['?seats=12', 'focus', [1, 0]],
    ['?seats=16', 'focus', [1, 0]],
    ['?seats=24', 'focus', [1, 0]],
    ['?seats=40', 'focus', [1, 0]],
    ['?seats=12&mode=grid', 'grid', [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0]],
    ['?seats=4&mode=focus&focus=3', 'focus', [3, 0]],
    ['?seats=6&focus=5', 'focus', [5, 0]],
  ])('reads %s', async (search, mode, seats) => {
    await visit(`/dev/table${search}`)
    await screen.findByRole('region', { name: 'Game table' })
    expect(document.querySelector('[data-layout]')).toHaveAttribute('data-layout', mode)
    expect(panels()).toEqual(seats)
  })

  it.each([16, 24, 40])(
    'draws a table of %i seats as a tile for each opponent and one board',
    async (seats) => {
      await visit(`/dev/table?seats=${seats}`)
      await screen.findByRole('region', { name: 'Game table' }, { timeout: scaled(8000) })
      expect(document.querySelectorAll('[data-tile-seat]')).toHaveLength(seats - 1)
      expect(document.querySelectorAll('[data-slot="tile-strip"] > li')).toHaveLength(seats - 1)
      expect(panels()).toEqual([1, 0])
    },
    20_000,
  )

  it.each(['?seats=1', '?seats=abc', '?mode=sideways&seats=3'])(
    'ignores the nonsense in %s',
    async (search) => {
      await visit(`/dev/table${search}`)
      await screen.findByRole('region', { name: 'Game table' })
      expect(panels().length).toBeGreaterThanOrEqual(2)
      expect(panels().length).toBeLessThanOrEqual(4)
    },
  )

  it('is the real table, with its top bar, turn badge and side column, and no header of the shell', async () => {
    await visit('/dev/table?seats=2')
    await screen.findByRole('region', { name: 'Game table' })
    expect(screen.getByRole('button', { name: 'Table menu' })).toBeInTheDocument()
    expect(document.querySelector('[data-slot="banner"]')).toHaveTextContent(
      "Bo's turn · Round 3 · Declare blockers",
    )
    expect(screen.getByRole('complementary', { name: 'Commands, log, chat and stack' })).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: 'Main' })).toBeNull()
  })
})

const findPrimary = (): Promise<HTMLElement> => waitFor(() => primaryButton())

describe('/dev/table with a prompt', () => {
  it('shows no decision by default', async () => {
    await visit('/dev/table?seats=2')
    await screen.findByRole('region', { name: 'Game table' })
    expect(document.querySelector('[data-decision]')).toBeNull()
    expect(maybePrimaryButton()).toBeNull()
  })

  it.each(['?seats=2&prompt=priority', '?seats=4&mode=grid&prompt=priority'])(
    'shows the priority prompt for %s, with legal cards marked',
    async (search) => {
      await visit(`/dev/table${search}`)
      await screen.findByRole('region', { name: 'Game table' })
      expect(document.querySelector('[data-decision="Priority"]')).not.toBeNull()
      expect(primaryButton()).toBeEnabled()
      expect(document.querySelectorAll('[data-highlight="legal"]').length).toBeGreaterThan(3)
      expect(document.querySelectorAll('[data-highlight="dimmed"]').length).toBeGreaterThan(3)
    },
  )

  it('lets the prompt be answered, which clears it', async () => {
    await visit('/dev/table?seats=2&prompt=priority')
    const pass = await findPrimary()
    await act(async () => pass.click())
    expect(document.querySelector('[data-decision]')).toBeNull()
    expect(document.querySelectorAll('[data-highlight]')).toHaveLength(0)
  })

  it('?prompt=priority-byhand reads the by-hand words, and ?prompt=priority the usual ones', async () => {
    await visit('/dev/table?seats=2&prompt=priority-byhand')
    expect(await screen.findByText(BY_HAND_WORDS)).toHaveAttribute('data-slot', 'prompt-text')
    cleanup()
    await visit('/dev/table?seats=2&prompt=priority')
    await findPrimary()
    expect(screen.queryByText(BY_HAND_WORDS)).toBeNull()
  })

  it('ignores a prompt it does not know', async () => {
    await visit('/dev/table?seats=2&prompt=nonsense')
    await screen.findByRole('region', { name: 'Game table' })
    expect(document.querySelector('[data-decision]')).toBeNull()
  })
})

describe('/dev/table with the controls of the Priority prompt', () => {
  it.each([
    ['priority', 'Resolve Lightning Bolt', 'resolve-all'],
    ['priority-main', 'Next: Combat', 'secondary-action'],
    ['priority-wait', 'Continue', 'secondary-action'],
  ])('?prompt=%s reads "%s" with %s beside it', async (prompt, label, beside) => {
    await visit(`/dev/table?seats=2&prompt=${prompt}`)
    await screen.findByRole('region', { name: 'Game table' })
    expect(await findPrimary()).toHaveTextContent(label)
    expect(document.querySelector(`[data-slot="${beside}"]`)).not.toBeNull()
    // Over the three spells of ?prompt=priority "Resolve all" takes the place of "End turn", which waits in the menu.
    expect(document.querySelector('[data-slot="secondary-action"]') !== null).toBe(
      beside === 'secondary-action',
    )
    expect(document.querySelector('[data-slot="yield-indicator"]')).toBeNull()
  })

  it('?prompt=priority-end draws only "End turn", with no primary button', async () => {
    await visit('/dev/table?seats=2&prompt=priority-end')
    await screen.findByRole('region', { name: 'Game table' })
    const endTurn = await waitFor(() =>
      must(document.querySelector<HTMLElement>('[data-slot="secondary-action"]')),
    )
    expect(endTurn).toHaveTextContent('End turn')
    expect(document.querySelector('[data-slot="primary-action"]')).toBeNull()
  })

  it.each([
    ['priority-wait', 'secondary-action', 'Passing until the end of turn'],
    ['priority', 'resolve-all', 'Passing until the stack is empty'],
  ])(
    '?prompt=%s starts a yield from %s as the server would: the prompt gives way to "%s", which can be stopped',
    async (prompt, slot, words) => {
      await visit(`/dev/table?seats=2&prompt=${prompt}`)
      await findPrimary()
      await act(async () => document.querySelector<HTMLElement>(`[data-slot="${slot}"]`)?.click())
      expect(document.querySelector('[data-decision]')).toBeNull()
      expect(await screen.findByText(words)).toBeInTheDocument()
      expect(document.querySelectorAll('[data-highlight]')).toHaveLength(0)

      await act(async () => screen.getByRole('button', { name: 'Stop passing' }).click())
      expect(document.querySelector('[data-slot="yield-indicator"]')).toBeNull()
    },
  )

  it.each([
    ['yield', 'Passing until the end of turn'],
    ['yield-resolve', 'Passing until the stack is empty'],
    ['yield-turn', 'Passing until your next turn'],
    ['pass-turn', 'Passing until your turn; you are asked only real choices'],
  ])(
    '?prompt=%s starts passing: "%s", no decision and nothing to press but Stop passing',
    async (prompt, words) => {
      await visit(`/dev/table?seats=2&prompt=${prompt}`)
      await screen.findByRole('region', { name: 'Game table' })
      expect(await screen.findByText(words)).toBeInTheDocument()
      expect(document.querySelector('[data-decision]')).toBeNull()
      expect(maybePrimaryButton()).toBeNull()
      expect(screen.getByRole('button', { name: 'Stop passing' })).toBeEnabled()
    },
  )
})

describe('/dev/table with the viewer’s own turn', () => {
  it.each(['?seats=2&turn=you', '?seats=4&turn=you&prompt=priority', '?seats=12&turn=you'])(
    'lights the your-turn cue for %s',
    async (search) => {
      await visit(`/dev/table${search}`)
      await screen.findByRole('region', { name: 'Game table' })
      expect(document.querySelector('[data-slot="banner"]')).toHaveTextContent(/^Your turn · Round \d+ · /)
      // The turn badge, the shared strip (its section and the glowing sheet in it) and the viewer's own panel.
      const lit = [...document.querySelectorAll('[data-your-turn]')].map(
        (element) =>
          element.getAttribute('data-slot') ??
          element.getAttribute('data-region') ??
          `seat ${element.getAttribute('data-seat')}`,
      )
      expect(lit).toEqual(['banner', 'shared', 'shared-sheet', 'seat 0'])
      expect(document.querySelector('section[data-seat="0"]')).toHaveAttribute('data-your-turn', 'true')
    },
  )

  it.each(['?seats=2', '?seats=2&turn=them', '?seats=2&turn=1'])('shows no cue for %s', async (search) => {
    await visit(`/dev/table${search}`)
    await screen.findByRole('region', { name: 'Game table' })
    expect(document.querySelector('[data-your-turn]')).toBeNull()
  })
})

describe('/dev/table with table effects', () => {
  const buttons = (): string[] =>
    [...screen.getByRole('group', { name: 'Table effects (development)' }).querySelectorAll('button')].map(
      (button) => button.textContent ?? '',
    )

  it.each(['?seats=2&bar=1', '?seats=2&bar=1&fx=cast'])(
    'offers a button for every move once `bar=1` opens it (%s)',
    async (search) => {
      await visit(`/dev/table${search}`)
      await screen.findByRole('region', { name: 'Game table' })
      expect(buttons()).toEqual(['Effects', ...DEV_FX])
      expect(document.querySelector('[data-fx]')).toBeNull()
    },
  )

  it.each(['?seats=2', '?seats=2&fx=cast', '?seats=2&bar=0'])(
    'folds the bar behind one button for %s',
    async (search) => {
      await visit(`/dev/table${search}`)
      await screen.findByRole('region', { name: 'Game table' })
      expect(buttons()).toEqual(['Effects'])
    },
  )

  // A fake clock: the move waits for FIRST_MOVE_MS of the test's time, however long the page took to load.
  it('plays the move named by `fx` once the page has loaded, with the effect on', async () => {
    installFakeClock()
    try {
      await visit('/dev/table?seats=2&fx=damage&slow=4')
      expect(screen.getByRole('region', { name: 'Game table' })).toBeInTheDocument()
      await settle(FIRST_MOVE_MS - 1)
      expect(document.querySelector('[data-fx]')).toBeNull()
      await settle(1)
      expect(document.querySelector('[data-fx="damaged"]')).not.toBeNull()
      expect(document.querySelectorAll('[data-slot="fx-float"]').length).toBeGreaterThan(0)
    } finally {
      await flushFakeClock()
    }
  })

  it('plays a move when its button is pressed, which changes the table either way', async () => {
    await visit('/dev/table?seats=2&bar=1')
    await screen.findByRole('region', { name: 'Game table' })
    const bo = (): string =>
      document.querySelector('section[data-seat="1"] [data-slot="life"]')?.textContent ?? ''
    expect(bo()).toContain('38')
    await act(async () => screen.getByRole('button', { name: 'life' }).click())
    expect(bo()).toContain('33')
    // Effects follow the build: off under vitest unless the address asks for one.
    expect(document.querySelector('[data-fx]')).toBeNull()
  })

  it('draws the effect of a pressed button once the address has asked for effects', async () => {
    await visit('/dev/table?seats=2&fx=enter&bar=1')
    await screen.findByRole('region', { name: 'Game table' })
    await act(async () => screen.getByRole('button', { name: 'life' }).click())
    expect(document.querySelector('[data-slot="life"][data-fx]')).not.toBeNull()
  })

  it('stretches the effects by `slow` and leaves the table alone without it', async () => {
    await visit('/dev/table?seats=2&slow=4')
    const table = await screen.findByRole('region', { name: 'Game table' })
    expect(table.style.getPropertyValue('--fx-slow')).toBe('4')
    cleanup()
    await visit('/dev/table?seats=2')
    expect((await screen.findByRole('region', { name: 'Game table' })).getAttribute('style')).toBeNull()
  })

  it.each(['?seats=2&fx=zap', '?seats=2&slow=500', '?seats=2&slow=0.5', '?seats=2&slow=fast'])(
    'ignores the nonsense in %s',
    async (search) => {
      installFakeClock()
      try {
        await visit(`/dev/table${search}`)
        const table = screen.getByRole('region', { name: 'Game table' })
        expect(table.getAttribute('style')).toBeNull()
        await settle(FIRST_MOVE_MS * 2)
        expect(document.querySelector('[data-fx]')).toBeNull()
      } finally {
        await flushFakeClock()
      }
    },
  )
})

describe('/dev/table with stops', () => {
  /** The dock's Stops panel, opened once the table is drawn. */
  const panel = async (): Promise<HTMLElement> => {
    await screen.findByRole('button', { name: /^Stops/ })
    return openStops()
  }
  const lit = (): string[] =>
    [...document.querySelectorAll<HTMLElement>('[data-slot="stop"][aria-pressed="true"]')].map(
      (stop) => `${stop.dataset['side']}:${stop.dataset['step']}:${stop.dataset['keep']}`,
    )
  const stop = (side: string, step: string): HTMLElement => {
    const found = document.querySelector<HTMLElement>(
      `[data-slot="stop"][data-side="${side}"][data-step="${step}"]`,
    )
    if (found === null) throw new Error(`no stop at ${side} ${step}`)
    return found
  }

  it('shows the ladder with nothing lit when the address says nothing', async () => {
    await visit('/dev/table?seats=2')
    await panel()
    expect(document.querySelectorAll('[data-slot="stop"]')).toHaveLength(10)
    expect(lit()).toEqual([])
    expect(screen.getByRole('button', { name: 'Full Control: off' })).toHaveAttribute('aria-pressed', 'false')
  })

  it('lights the stops of ?stops=, a lasting one with its pin', async () => {
    await visit('/dev/table?seats=2&stops=own:main1,opp:end:keep,own:upkeep:keep')
    await panel()
    // The ladder shows one side at a time: the side of the turn (an opponent's), then the other once picked.
    expect(lit()).toEqual(['Opponent:End:lasting'])
    await act(async () => screen.getByRole('button', { name: /^Mine/ }).click())
    expect(lit()).toEqual(['Own:Upkeep:lasting', 'Own:Main1:turn'])
    expect(stop('Own', 'Upkeep')).toHaveAccessibleName(
      'Your upkeep stop: on every turn. Press to turn it off',
    )
    expect(stop('Own', 'Main1')).toHaveAccessibleName(
      'Your precombat main stop: on for one turn. Press to turn it off',
    )
  })

  it('lets a stop be set and cleared as the server would: the icon follows the answer', async () => {
    await visit('/dev/table?seats=2&stops=own:main1')
    await panel()
    await act(async () => screen.getByRole('button', { name: /^Mine/ }).click())
    await act(async () => stop('Own', 'Draw').click())
    expect(lit()).toEqual(['Own:Draw:turn', 'Own:Main1:turn'])
    await act(async () => stop('Own', 'Main1').click())
    expect(lit()).toEqual(['Own:Draw:turn'])
  })

  it.each([
    ['held', 'Full Control: held'],
    ['next', 'Full Control: next window'],
  ])('shows ?fc=%s as "%s"', async (fc, name) => {
    await visit(`/dev/table?seats=2&fc=${fc}`)
    await panel()
    expect(await screen.findByRole('button', { name })).toHaveAttribute('aria-pressed', 'true')
  })

  it('has no yield controls in the Priority prompt under ?fc=held', async () => {
    await visit('/dev/table?seats=2&prompt=priority&fc=held')
    await screen.findByRole('region', { name: 'Game table' })
    await waitFor(() => primaryButton())
    expect(document.querySelector('[data-slot="secondary-action"]')).toBeNull()
    expect(document.querySelector('[data-slot="more-passing"]')).toBeNull()
  })

  it.each(['?seats=2&stops=', '?seats=2&stops=nonsense', '?seats=2&stops=own:untap', '?seats=2&fc=on'])(
    'ignores the nonsense in %s',
    async (search) => {
      await visit(`/dev/table${search}`)
      await panel()
      expect(lit()).toEqual([])
      expect(screen.getByRole('button', { name: 'Full Control: off' })).toBeInTheDocument()
    },
  )
})

describe('/dev/table in a production build', () => {
  it('answers not found and draws no fixture', async () => {
    vi.stubEnv('DEV', false)
    await visit('/dev/table?seats=4')
    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument()
    expect(document.querySelector('[data-seat]')).toBeNull()
    expect(document.querySelector('[data-fixture]')).toBeNull()
  })
})
