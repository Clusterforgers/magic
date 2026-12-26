// Goal: a spectator's session moves with the server: the table turns to a side only with the snapshot from there, a change of side leaves nothing of the history the other side was told, the side chosen is asked for again after a reload and forgotten with the tab, a player's session holds who watches and whether the own hand is hidden, and a player who is out keeps their seat while they look from another side, which they are given again after a reconnect.
import { beforeEach, describe, expect, it } from 'vitest'
import type { WatchSide } from '@/protocol/generated'
import { clone } from '@/test-utils/batches'
import { startSession } from '@/test-utils/harness'
import { GAME } from '@/test-utils/socketSetup'
import { lateJoin } from '@/test-utils/transcripts'
import { mySeat } from './store'
import { savedWatchSide, saveWatchSide } from './watchSide'

beforeEach(() => sessionStorage.clear())

/** The view from `side`, the table's for null. */
function viewFrom(side: number | null) {
  const state = clone(lateJoin.expected)
  state.viewer = side ?? state.players.length
  state.spectator = true
  return { type: 'Snapshot' as const, seq: 0, state }
}

const watching = (side: number | null) =>
  side === null ? { type: 'Watching' as const } : { type: 'Watching' as const, side }

function spectating() {
  const h = startSession()
  h.join(2)
  h.deliver(watching(0), viewFrom(0))
  return h
}

describe('a spectator’s side', () => {
  it('turns with its snapshot and not before', () => {
    const h = spectating()
    expect(h.state()).toMatchObject({ seat: 0, watchSide: 0, tableOnly: false })
    h.session.watchFrom(1)
    expect(h.sent().at(-1)).toEqual({ type: 'WatchFrom', side: { Player: 1 } })
    h.deliver(watching(1))
    expect(h.state()).toMatchObject({ watchSide: 0, view: { viewer: 0 } })
    h.deliver(viewFrom(1))
    expect(h.state()).toMatchObject({ seat: 1, watchSide: 1, view: { viewer: 1 } })
    h.session.watchFrom(null)
    h.deliver(watching(null), viewFrom(null))
    expect(h.state()).toMatchObject({ seat: 2, watchSide: null, view: { viewer: 2 } })
  })

  it('leaves the history of the side it came from behind', () => {
    const h = spectating()
    h.session.store.setState({ logNames: { 7: 'A card in a hand' } as never })
    h.deliver(watching(1), viewFrom(1))
    expect(h.state().logNames).toEqual({})
  })

  it('says it is the table’s only for an account that had a seat', () => {
    const h = spectating()
    h.deliver({ type: 'Watching', table_only: true }, viewFrom(null))
    expect(h.state()).toMatchObject({ watchSide: null, tableOnly: true })
  })

  it.each<[WatchSide]>([['Table'], [{ Player: 0 }], [{ Player: 11 }]])('keeps %j for its game', (side) => {
    expect(savedWatchSide('g')).toBeUndefined()
    saveWatchSide('g', side)
    expect(savedWatchSide('g')).toEqual(side)
    expect(savedWatchSide('other')).toBeUndefined()
  })

  it.each(['', 'x', '-1', '1.5'])('reads a kept "%s" as no choice', (text) => {
    sessionStorage.setItem('magic.watch.g', text)
    expect(savedWatchSide('g')).toBeUndefined()
  })
})

describe('a player who is watched', () => {
  it('holds who watches and changes its hand only when the server says so', () => {
    const h = startSession()
    h.join()
    h.deliver({ type: 'Spectators', count: 1, watchers: [{ name: 'Gina', side: 0 }] })
    expect(h.state().watchers).toEqual([{ name: 'Gina', side: 0 }])
    h.session.hideHand(true)
    expect(h.sent().at(-1)).toEqual({ type: 'HideHand', on: true })
    expect(h.state().handHidden).toBe(false)
    h.deliver({ type: 'HandHidden', on: true })
    expect(h.state().handHidden).toBe(true)
  })
})

describe('a player who is out', () => {
  /** The player's own view, with the seats of `lost` out of the game. */
  function playerView(lost: readonly number[]) {
    const state = { ...clone(lateJoin.expected), stage: 'Turns' as const, result: null }
    state.players = state.players.map((player) => ({
      ...player,
      lost: lost.includes(player.seat) ? ('Conceded' as const) : null,
    }))
    return { type: 'Snapshot' as const, seq: 0, state }
  }

  it('keeps their seat while they look from another side', () => {
    const h = startSession()
    h.join()
    h.deliver(playerView([0]))
    expect(mySeat(h.state())).toBe(0)
    h.session.watchFrom(1)
    h.deliver(watching(1), viewFrom(1))
    expect(h.state()).toMatchObject({ seat: 1, watchSide: 1, heldSeat: 0 })
    expect(mySeat(h.state())).toBe(0)
    h.session.watchFrom(null)
    h.deliver(watching(null), viewFrom(null))
    expect(mySeat(h.state())).toBe(0)
  })

  it.each<[string, WatchSide | undefined, number[], number]>([
    ['they had chosen one', { Player: 1 }, [0], 1],
    ['they had chosen none', undefined, [0], 0],
    ['they play on', { Player: 1 }, [], 0],
  ])('asks for the side again after a reload once: %s', (_, saved, lost, times) => {
    const h = startSession()
    if (saved !== undefined) saveWatchSide(GAME, saved)
    h.join()
    h.deliver(playerView(lost))
    h.deliver(playerView(lost))
    expect(h.sentOf('WatchFrom')).toHaveLength(times)
  })
})
