// Goal: a part of the table is drawn anew only by a batch that changes what it shows: a turn's running clock, another player's figures, and a card it says nothing of draw no pod again, and every change a pod does show still arrives.
import { act } from '@testing-library/react'
import { Profiler } from 'react'
import { describe, expect, it } from 'vitest'
import { applyBatch, indexById } from '@/play/view'
import type { ObjectView, PlayerView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { useCommanderChips } from './CommanderChips'
import { useEnchantChips } from './enchantChips'
import { usePlayer } from './usePlayer'

const SEAT = 1

/** What a pod reads of its seat, drawn plainly. */
function Pod() {
  const player = usePlayer(SEAT)
  const { tax, damage } = useCommanderChips(SEAT)
  const enchants = useEnchantChips(SEAT)
  return <p>{[player?.life, tax.length, damage.length, ...enchants.map(({ text }) => text)].join(' ')}</p>
}

interface Change {
  player?: (player: PlayerView) => void
  other?: (player: PlayerView) => void
  card?: (card: ObjectView) => void
}

/** How often the pod is drawn by one batch that holds `change`, and what it says after. */
function drawn(change: Change): { times: number; text: string } {
  let times = 0
  const { store, container } = renderTable({
    seats: 4,
    ui: (
      <Profiler id="pod" onRender={() => (times += 1)}>
        <Pod />
      </Profiler>
    ),
  })
  const view = must(store.getState().view)
  const { objects, ...table } = clone(view)
  const seat = (at: number): PlayerView => must(table.players.find((player) => player.seat === at))
  change.player?.(seat(SEAT))
  change.other?.(seat(2))
  const card = must(objects.find((object) => object.zone === 'Battlefield'))
  change.card?.(card)
  times = 0
  act(() => {
    const next = applyBatch(view, {
      from_seq: 1,
      events: [],
      table,
      objects: change.card === undefined ? [] : [card],
      gone: [],
    })
    store.setState({ view: next, objectsById: indexById(next.objects) })
  })
  return { times, text: container.textContent }
}

describe('a pod', () => {
  it.each<[string, Change]>([
    ['the clock of its own turn', { player: (player) => void (player.turn_time_ms = 999_000) }],
    ['the life of another seat', { other: (player) => void (player.life -= 7) }],
    [
      'a card that turns',
      { card: (card) => card.permanent && void (card.permanent.tapped = !card.permanent.tapped) },
    ],
  ])('is not drawn anew for %s', (_what, change) => {
    expect(drawn(change).times).toBe(0)
  })

  it.each<[string, Change, string]>([
    ['its life', { player: (player) => void (player.life = 3) }, '3 '],
    [
      'its life with the clock',
      {
        player: (player) => {
          player.life = 4
          player.turn_time_ms = 999_000
        },
      },
      '4 ',
    ],
    [
      'a Curse on it',
      {
        card: (card) => {
          card.name = 'Curse of Made-Up Woe'
          card.attached_player = SEAT
        },
      },
      'Curse',
    ],
  ])('is drawn once for %s', (_what, change, words) => {
    const { times, text } = drawn(change)
    expect(times).toBe(1)
    expect(text).toContain(words)
  })
})
