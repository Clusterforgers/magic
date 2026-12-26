// Goal: the cards of a pod's graveyard and exile that matter are named in the pod: a press plays the one the game lets the viewer play and opens no list, a press on any other opens the list of the pile it lies in, "+N" counts the rest that matter, a line pod names only the usable ones; and every case of the development scene draws a pod that says it.
import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { ObjectId } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { POD_CASES, withPod } from './dev/podScene'
import { MarksContext, createMarksStore, markCards } from './prompt/marks'
import { PileUses, SeatPiles } from './SeatPiles'

function show(spec: string, line = false) {
  const fixture = withPod(buildFixture({ seats: 2 }), spec)
  const graveyard = fixture.view.players[0]?.graveyard.cards ?? []
  const exile = fixture.view.objects
    .filter((object) => object.zone === 'Exile' && object.owner === 0)
    .map((object) => object.id)
  const marks = createMarksStore()
  const table = renderTable({
    fixture,
    ui: (
      <MarksContext value={marks}>
        {line ? (
          <PileUses graveyard={graveyard} exile={exile} />
        ) : (
          <SeatPiles owner="Alice" graveyard={graveyard} exile={exile} list />
        )}
      </MarksContext>
    ),
  })
  const choose = vi.fn()
  const allow = (ids: readonly ObjectId[]): void =>
    act(() => marks.publish(markCards([...graveyard, ...exile], ids), choose, false))
  const rows = (): HTMLElement[] => [...table.container.querySelectorAll<HTMLElement>('[data-pile-card]')]
  return { ...table, graveyard, exile, allow, choose, rows }
}

describe('the cards of the piles in a pod', () => {
  it.each(['uses', 'eighty', 'exile', 'uses.exile'])(
    'of %s that can be played are played by a press',
    (spec) => {
      const { graveyard, exile, allow, choose, rows } = show(`quiet.${spec}`)
      const id = must([...graveyard, ...exile].at(-1))
      allow([id])
      const [first] = rows().filter((row) => row.dataset.legal !== undefined)
      expect(must(first).dataset.pileCard).toBe(String(id))
      fireEvent.click(must(first))
      expect(choose.mock.calls[0]?.[0]).toBe(id)
      expect(screen.queryByRole('dialog')).toBeNull()
    },
  )

  it.each([
    ['uses', 'graveyard'],
    ['exile', 'exile'],
  ])('of %s open the list of the %s when they cannot', async (spec, zone) => {
    const { choose, rows } = show(`quiet.${spec}`)
    fireEvent.click(must(rows()[0]))
    const dialog = await screen.findByRole('dialog', { name: new RegExp(zone, 'i') })
    await waitFor(() => expect(dialog.querySelectorAll('button[data-object-id]').length).toBeGreaterThan(0))
    expect(choose).not.toHaveBeenCalled()
  })

  it('that matter and have no line are counted', () => {
    const { container, graveyard, allow, rows } = show('quiet.eighty')
    allow(graveyard)
    expect(container.querySelector('[data-slot="pile-more"]')).toHaveTextContent(
      `+${graveyard.length - rows().length}`,
    )
  })

  it.each([
    ['uses', /^Can be used from here: \S.*\+\d+$/],
    ['piles', null],
  ])('of %s that can be used are named on one line of a pod too low for the list', (spec, line) => {
    const fixture = withPod(buildFixture({ seats: 2 }), `quiet.${spec}`)
    const { container } = renderTable({
      fixture,
      ui: (
        <SeatPiles
          owner="Alice"
          graveyard={spec === 'uses' ? (fixture.view.players[0]?.graveyard.cards ?? []) : []}
          exile={[]}
          list={false}
          names
        />
      ),
    })
    const names = container.querySelector('[data-slot="pile-names"]')
    if (line === null) expect(names).toBeNull()
    else expect(names?.textContent).toMatch(line)
  })

  it('are chips of a line pod only where they can be used', () => {
    const { container, graveyard, allow } = show('quiet.eighty', true)
    const uses = (): number => container.querySelectorAll('[data-slot="pile-use"]').length
    const before = uses()
    allow(graveyard)
    expect(uses()).toBe(graveyard.length)
    expect(before).toBeLessThan(graveyard.length)
  })
})

describe('a line pod', () => {
  it.each(['uses', 'exile', 'uses.exile'])('of %s keeps the first card to use now to the last', (spec) => {
    const { container, graveyard, exile, allow } = show(`quiet.${spec}`, true)
    const kept = (): (string | null)[] =>
      [...container.querySelectorAll<HTMLElement>('[data-slot="pile-use"]')].map((chip) =>
        chip.getAttribute('data-give'),
      )
    expect(kept().filter(Boolean)).toEqual([])
    allow([...graveyard, ...exile].slice(-2))
    expect(kept().filter(Boolean)).toEqual(['-1'])
    expect(kept()[0]).toBe('-1')
  })
})

describe('the development scene', () => {
  const says = (spec: string): string => {
    const { view, names } = withPod(buildFixture({ seats: 2 }), spec)
    return JSON.stringify({ view, names })
  }

  it.each(Object.keys(POD_CASES))('%s changes what a pod says', (name) => {
    expect(says(name)).not.toBe(says(''))
  })
})
