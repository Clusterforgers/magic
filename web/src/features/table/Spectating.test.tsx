// Goal: a spectator's table is drawn from the side they sit on: the bar names the side and what is seen from it, one press or key moves to each other side and back to the table, a hidden hand is card backs with its sentence, an account that had a seat is offered no side, nothing of a player's controls shows, and nobody at the table is called "you" on any side or in a film; a player sees who watches from where, is told once by a notice they answer in one press, and turns their hand off and on for this game; a player who is out with their whole team has the same bar in place of their controls, with the sides of those who still play, and keeps their own seat.
import { fireEvent, screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { renderTable } from '@/test-utils/tableHarness'
import type { TableSetup } from '@/test-utils/tableHarness'
import type { PlayState } from '@/play/store'
import type { PlayerId, WatcherView } from '@/protocol/generated'
import { useViewerSeat } from './names'
import { sideOfKey } from './watching/useWatchKeys'
import { watchedNotices } from './watching/watchedStore'
import { mayLook, watchingText, whereWatches, whoWatches } from './watching/watcherWords'

interface Watch {
  side?: PlayerId | null
  hiding?: PlayerId[]
  tableOnly?: boolean
}

/** The fixture as a spectator on `side` sees it: that seat's hand unless it hides, no other, no decision. */
function spectating({ side = null, hiding = [], tableOnly = false }: Watch = {}) {
  return (state: PlayState): PlayState => {
    const view = state.view
    if (view === null) return state
    const seats = view.players.length
    return {
      ...state,
      // As the session has it: the side's seat is the one the table is drawn from.
      seat: side ?? seats,
      pending: null,
      watchSide: side,
      tableOnly,
      view: {
        ...view,
        viewer: side ?? seats,
        spectator: true,
        hiding,
        players: view.players.map((player) => ({
          ...player,
          hand: {
            count: player.hand.count,
            cards: player.seat === side && !hiding.includes(side) ? player.hand.cards : null,
          },
        })),
      },
    }
  }
}

const slot = (container: HTMLElement, name: string) => container.querySelector(`[data-slot="${name}"]`)

beforeEach(() => {
  sessionStorage.clear()
  watchedNotices.setState({ games: new Set() })
})

/** The seat the words of a table call "you". */
function Viewer() {
  return <output data-slot="viewer">{String(useViewerSeat())}</output>
}

describe('who a table calls "you"', () => {
  it.each<[string, TableSetup, string]>([
    ['a player', {}, '0'],
    ['a spectator of the table', { state: spectating() }, 'null'],
    ['a spectator on a side', { state: spectating({ side: 1 }) }, 'null'],
    ['a film seen from a seat', { options: { replay: true } }, 'null'],
  ])('is the seat of %s alone', (_, setup, seat) => {
    const { container } = renderTable({ ...setup, ui: <Viewer /> })
    expect(slot(container, 'viewer')).toHaveTextContent(seat)
  })
})

describe('a spectator’s table', () => {
  it.each<[string, (state: PlayState) => PlayState]>([
    [
      'the opening hands',
      (state) => ({
        ...state,
        view: state.view && {
          ...state.view,
          stage: 'Mulligan',
          players: state.view.players.map((player) => ({ ...player, mulligan: 'Deciding' })),
        },
      }),
    ],
    ['combat', (state) => state],
  ])('speaks of nobody at the table as "you" while it is drawn from a side, in %s', (_, change) => {
    const { container } = renderTable({ state: (state) => change(spectating({ side: 0 })(state)) })
    const spoken = [...container.querySelectorAll('[data-region] *, [role="status"], section')]
      .filter((node) => node.closest('[data-slot="watching"]') === null)
      .flatMap((node) => [
        node.getAttribute('aria-label') ?? '',
        ...[...node.childNodes]
          .filter((child) => child.nodeType === 3)
          .map((child) => child.textContent ?? ''),
      ])
      .filter((text) => /\byou(rs?)?\b/i.test(text))
    expect(spoken).toEqual([])
    expect(screen.queryByRole('tab', { name: /^Commands/ })).toBeNull()
  })

  it('names the side and shows its hand, with none of the player’s controls', () => {
    const { container } = renderTable({ state: spectating({ side: 0 }) })
    const bar = slot(container, 'watching') as HTMLElement
    expect(within(bar).getByRole('status')).toHaveTextContent(
      /^Watching from .+'s side.*You see .+'s hand\.$/,
    )
    expect(slot(container, 'hidden-hand')).toBeNull()
    for (const name of [/^Pass|^Resolve|^End turn/, /^Hide my hand/])
      expect(screen.queryByRole('button', { name })).toBeNull()
    for (const name of ['spectator-count', 'watched-notice', 'show-hand'])
      expect(slot(container, name)).toBeNull()
  })

  it.each([
    ['a hidden hand', { side: 0, hiding: [0] }, /keeps their hand hidden/],
    ['the table', {}, /Watching the table/],
    ['an account that had a seat', { tableOnly: true }, /You have had a seat in this game/],
  ] as const)('says why there is no hand to see: %s', (_, watch, words) => {
    renderTable({ state: spectating(watch as Watch) })
    expect(screen.getAllByText(words).length).toBeGreaterThan(0)
  })

  it('is told nothing as if it were the player', () => {
    const note = { Public: { NothingToDo: { player: 0, kind: 'Block' } } } as const
    const at = (state: PlayState): PlayState => ({ ...state, log: [{ seq: 0, event: note }] as never })
    const step = (state: PlayState): PlayState => ({
      ...state,
      view: state.view && { ...state.view, turn: { ...state.view.turn, step: 'DeclareBlockers' } },
    })
    const playing = renderTable({ state: (state) => at(step({ ...state, pending: null })) })
    expect(slot(playing.container, 'nothing-to-do')).not.toBeNull()
    playing.unmount()
    const { container } = renderTable({ state: (state) => at(step(spectating({ side: 0 })(state))) })
    expect(slot(container, 'nothing-to-do')).toBeNull()
  })

  it('moves by the bar and by the keys, and offers no side to who had a seat', () => {
    const moved: (PlayerId | null)[] = []
    const session = { watchFrom: (seat: PlayerId | null) => moved.push(seat) > 0 }
    const { container, unmount } = renderTable({ state: spectating({ side: 0 }), session })
    const bar = within(screen.getByRole('group', { name: 'Watch from' }))
    expect(slot(container, 'watching')).toBe(screen.getByRole('group', { name: 'Watch from' }))
    fireEvent.click(bar.getByRole('button', { name: "Watch from Bo's side" }))
    fireEvent.click(bar.getByRole('button', { name: 'Watch the table, no hand' }))
    fireEvent.keyDown(document.body, { key: '2' })
    fireEvent.keyDown(document.body, { key: '0' })
    fireEvent.keyDown(document.body, { key: '9' })
    fireEvent.keyDown(document.body, { key: '2', ctrlKey: true })
    expect(moved).toEqual([1, null, 1, null])
    unmount()
    renderTable({ state: spectating({ tableOnly: true }), session })
    expect(screen.queryByRole('group', { name: 'Watch from' })).toBeNull()
    expect(screen.queryByRole('button', { name: /^Watch from/ })).toBeNull()
    fireEvent.keyDown(document.body, { key: '1' })
    expect(moved).toHaveLength(4)
  })

  it.each([
    ['1', 4],
    ['3', 6],
    ['4', undefined],
    ['0', null],
    ['a', undefined],
    ['10', undefined],
  ])('reads the key %s as the side %s', (key, side) => {
    expect(sideOfKey(key, [4, 5, 6])).toBe(side)
  })
})

/** The page's player (seat 0) once the seats of `lost` left the game, looking from `side` or not yet (undefined). */
function outOf({ lost, teams, side }: { lost: number[]; teams?: number[]; side?: number }) {
  return (state: PlayState): PlayState => {
    const from = side === undefined ? state : { ...spectating({ side })(state), heldSeat: state.seat }
    const view = from.view
    if (view === null) return from
    return {
      ...from,
      pending: null,
      watchers: [{ name: 'Gina', side: 0, sees_hands: true }],
      view: {
        ...view,
        ...(teams === undefined ? {} : { house_rules: { teams: { mode: 'teams', seats: teams } } }),
        players: view.players.map((player) => ({
          ...player,
          lost: lost.includes(player.seat) ? 'Conceded' : null,
        })),
      },
    }
  }
}

describe('a player who is out', () => {
  it.each<[string, { lost: number[]; teams?: number[]; side?: number }, number[] | null]>([
    ['nobody lost', { lost: [] }, null],
    ['another one lost', { lost: [1] }, null],
    ['they lost', { lost: [0] }, [1, 2, 3]],
    ['they lost and another one too', { lost: [0, 2] }, [1, 3]],
    ['a teammate plays on', { lost: [0], teams: [0, 1, 0, 1] }, null],
    ['the whole team lost', { lost: [0, 2], teams: [0, 1, 0, 1] }, [1, 3]],
    ['they look from a side', { lost: [0], side: 2 }, [1, 2, 3]],
  ])('chooses a side when %s: %o', (_, state, sides) => {
    const moved: (PlayerId | null)[] = []
    const session = { watchFrom: (seat: PlayerId | null) => moved.push(seat) > 0 }
    const { container } = renderTable({ seats: 4, state: outOf(state), session })
    const bar = slot(container, 'watching')
    expect(bar !== null).toBe(sides !== null)
    if (bar === null || sides === null) return
    // Nobody looks at the hand of one who has none.
    for (const name of ['spectator-count', 'watched-notice']) expect(slot(container, name)).toBeNull()
    for (const button of within(bar as HTMLElement).getAllByRole('button')) fireEvent.click(button)
    expect(moved).toEqual([null, ...sides])
    expect(within(bar as HTMLElement).getByRole('status')).toHaveTextContent(
      state.side === undefined ? /^You are out of the game/ : /^Watching from .+'s side/,
    )
  })
})

const gina: WatcherView = { name: 'Gina', side: 0 }
const hal: WatcherView = { name: 'Hal' }
const ivo: WatcherView = { name: 'Ivo', table_only: true }

describe('a player who is watched', () => {
  const watched = (watchers: WatcherView[], handHidden = false) => ({
    state: (state: PlayState): PlayState => ({ ...state, watchers, handHidden }),
  })

  it('sees nothing of it while nobody watches', () => {
    const { container } = renderTable()
    for (const name of ['spectator-count', 'watched-notice']) expect(slot(container, name)).toBeNull()
  })

  it('opens the eye to who watches from where and to the switch', () => {
    const hides: boolean[] = []
    const session = { hideHand: (on: boolean) => hides.push(on) > 0 }
    const harness = renderTable({ ...watched([gina, hal, ivo]), session })
    const eye = screen.getByRole('button', { name: /3 people are watching/ })
    expect(eye).toHaveTextContent('3')
    fireEvent.click(eye)
    const rows = screen.getAllByRole('listitem').map((row) => row.textContent)
    expect(rows).toEqual(expect.arrayContaining(['Ginayour side', 'Halthe table']))
    const toggle = screen.getByRole('switch', { name: 'Spectators see my hand' })
    expect(toggle).toBeChecked()
    expect(toggle.closest('label')).toHaveTextContent('They see your cards in this game.')
    fireEvent.click(toggle)
    harness.update(() => ({ handHidden: true }))
    expect(toggle).not.toBeChecked()
    expect(toggle.closest('label')).toHaveTextContent('They see card backs in this game.')
    fireEvent.click(toggle)
    expect(hides).toEqual([true, false])
    expect(slot(harness.container, 'watched-notice'), 'opening the eye answers the notice').toBeNull()
  })

  it.each([
    ['Hide my hand from spectators', [true]],
    ['Close, spectators may see my hand', []],
  ])('is told once, and "%s" ends the notice', (name, sent) => {
    const hides: boolean[] = []
    const session = { hideHand: (on: boolean) => hides.push(on) > 0 }
    const harness = renderTable({ ...watched([gina, hal]), session })
    expect(screen.getByRole('group', { name: 'Gina and Hal can see your hand' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name }))
    expect(hides).toEqual(sent)
    expect(slot(harness.container, 'watched-notice')).toBeNull()
    harness.update(() => ({ watchers: [gina, hal, { name: 'Jo', side: 0 }] }))
    expect(slot(harness.container, 'watched-notice')).toBeNull()
  })

  it.each([
    ['only one who had a seat watches', [ivo], false],
    ['the hand is hidden already', [gina], true],
  ])('is not warned while %s', (_, watchers, handHidden) => {
    const { container } = renderTable(watched(watchers, handHidden))
    expect(slot(container, 'watched-notice')).toBeNull()
    expect(slot(container, 'spectator-count')).not.toBeNull()
  })

  it('finds the help in the table menu of a phone, where the eye has its place in the bar', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({
      matches: query === '(max-width: 639px)',
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }))
    const harness = renderTable()
    expect(screen.getByRole('button', { name: 'Help' })).toBeInTheDocument()
    harness.update(() => ({ watchers: [gina] }))
    expect(screen.queryByRole('button', { name: 'Help' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Table menu' }))
    for (const name of ['Rules lexicon', 'Table tour'])
      expect(screen.getByRole('button', { name })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Signs and keys' }))
    expect(await screen.findByRole('dialog', { name: /signs/i })).toBeInTheDocument()
    vi.unstubAllGlobals()
  })

  it('words who watches by number and place', () => {
    expect([1, 3].map(watchingText)).toEqual(['1 person is watching', '3 people are watching'])
    expect([[], [gina], [gina, hal], [gina, hal, ivo]].map(whoWatches)).toEqual([
      '',
      'Gina',
      'Gina and Hal',
      'Gina and 2 more',
    ])
    expect(mayLook([gina, hal, ivo])).toEqual([gina, hal])
    expect(whereWatches(gina, 1, () => 'Bo')).toBe("Bo's side")
  })
})
