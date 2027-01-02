// Goal: the piles of a board stay as the last priority opened them until the turn ends, whatever comes between, so no pass resizes the board; a question's own cards leave their piles only while it is asked.
import { act } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { useLaidApart } from './useLaidApart'

type Asked = 'priority' | 'question' | 'theirs' | null
/** What is asked, the cards it marks, the turn, and the cards that stand alone then. */
type Step = [Asked, ObjectId[], number, ObjectId[]]

const KINDS = { priority: { Priority: {} }, question: { PayMana: {} }, theirs: { Priority: {} } }

let marked: ReadonlySet<ObjectId> = new Set()
function Board() {
  // Another decision, or none, draws the board anew with its marks.
  usePlay((state) => state.pending)
  return <p>{[...useLaidApart(marked)].toSorted((a, b) => a - b).join()}</p>
}

describe('useLaidApart', () => {
  it.each<[string, Step[]]>([
    [
      'keeps what priority opened between two of them',
      [
        ['priority', [1, 2], 1, [1, 2]],
        [null, [], 1, [1, 2]],
        ['priority', [1, 2], 1, [1, 2]],
      ],
    ],
    [
      'takes the cards of the newest priority, and keeps them over one that marks none',
      [
        ['priority', [1, 2], 1, [1, 2]],
        ['priority', [2, 3], 1, [2, 3]],
        ['priority', [], 1, [2, 3]],
      ],
    ],
    [
      'adds the cards of a question for as long as it is asked',
      [
        ['priority', [1, 2], 1, [1, 2]],
        ['question', [2], 1, [1, 2]],
        ['question', [7, 8], 1, [1, 2, 7, 8]],
        [null, [], 1, [1, 2]],
      ],
    ],
    [
      'closes them all with the turn',
      [
        ['priority', [1, 2], 1, [1, 2]],
        [null, [], 2, []],
        ['question', [5], 2, [5]],
        [null, [], 2, []],
      ],
    ],
    [
      'keeps nothing of a question put to another seat',
      [
        ['theirs', [4], 1, [4]],
        [null, [], 1, []],
      ],
    ],
  ])('%s', (_what, steps) => {
    marked = new Set()
    const { store, container } = renderTable({ ui: <Board /> })
    for (const [asked, ids, turn, apart] of steps) {
      act(() => {
        const { view } = store.getState()
        const shown = must(view)
        marked = new Set(ids)
        store.setState({
          // Another object each time, as another decision is.
          pending:
            asked === null
              ? null
              : ({
                  id: Math.random(),
                  decision: { player: asked === 'theirs' ? 1 : 0, kind: KINDS[asked] },
                } as unknown as ReturnType<typeof store.getState>['pending']),
          view: { ...shown, turn: { ...shown.turn, number: turn } },
        })
      })
      expect(container.textContent, `${asked} ${ids.join()}`).toBe(apart.join())
    }
  })
})
