// Goal: the band under the top bar says of every other player who falls in a batch, by whom and by what, in the words of the log and of the strip, for the eye and for a screen reader, and goes after its time; it stays away for the viewer's own fall, for the fall that ends the game, for a table without timed cues, and it is told apart from a player who was out before.
import { act } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Fall, LossReason, PlayerView } from '@/protocol/generated'
import { cueDom, useCueClock } from '@/test-utils/cueTable'
import { batchOf, clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { applyBatchToStore } from './dev/applyBatch'
import { buildFixture } from './dev/fixture'
import { FALL_BANNER_MS, fallsBetween } from './FallBanner'

beforeEach(useCueClock)
afterEach(() => {
  vi.useRealTimers()
})

type Lost = readonly [seat: number, reason: LossReason, fall?: Fall]
const band = (): string | null => document.querySelector('[data-slot="fall-banner"]')?.textContent ?? null

/** A four-seat table at which `lost` fall in one batch; `over` ends the game with it. */
function table(lost: readonly Lost[], { cues = true, over = false } = {}) {
  const { store } = renderTable({ fixture: buildFixture({ seats: 4, permanents: 1 }), options: { cues } })
  const state = store.getState()
  const view = clone(must(state.view))
  for (const [seat, reason, fall] of lost) {
    const player = must(view.players.find((one) => one.seat === seat))
    player.lost = reason
    if (fall !== undefined) player.fall = fall
  }
  if (over) view.result = { Winner: 0 }
  act(() => {
    const events = lost.map(([player, reason]) => ({ Public: { PlayerLost: { player, reason } } }))
    applyBatchToStore(store, batchOf(view, { from_seq: must(state.seq), events }))
  })
}

const attack: Fall = { how: 'Attack', by: 1, amount: 10 } as Fall

describe('the band of a fall', () => {
  it.each<[string, readonly Lost[], string]>([
    ['by an attack', [[3, 'ZeroLife', attack]], "fell to Bo's attack for 10"],
    ['of a player who conceded', [[2, 'Conceded']], 'conceded'],
    ['with an empty library', [[2, 'EmptyLibrary']], 'had to draw from an empty library'],
  ])('says the fall %s', (_what, lost, words) => {
    table(lost)
    expect(band()).toContain(words)
    expect(document.querySelector('[data-slot="fall-announcement"]')).toHaveTextContent(words)
    expect(cueDom().ticker).toContain(words)
    act(() => {
      vi.advanceTimersByTime(FALL_BANNER_MS)
    })
    expect(band()).toBeNull()
  })

  it.each<[string, readonly Lost[], { cues?: boolean; over?: boolean }]>([
    ['of the viewer', [[0, 'ZeroLife']], {}],
    ['that ends the game', [[1, 'ZeroLife']], { over: true }],
    ['at a table without timed cues', [[1, 'ZeroLife']], { cues: false }],
  ])('is not drawn for the fall %s', (_what, lost, options) => {
    table(lost, options)
    expect(band()).toBeNull()
  })

  it('tells each of several who fall at once and nobody who was out before', () => {
    const seats = buildFixture({ seats: 4, permanents: 1 }).view.players
    const out = (which: readonly number[]): PlayerView[] =>
      seats.map((player) => (which.includes(player.seat) ? { ...player, lost: 'ZeroLife' } : player))
    const name = (seat: number): string => `P${seat}`
    expect(fallsBetween(out([1]), out([1, 2, 3]), 0, name)).toEqual([
      'P2 ran out of life',
      'P3 ran out of life',
    ])
  })
})
