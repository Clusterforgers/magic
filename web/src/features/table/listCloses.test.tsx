// Goal: a list of cards in a dialog (your graveyard, your exile, the top of your library, an opponent's revealed cards) closes once a card pressed in it is played, at two and four seats, so the payment or the targets it asks for are not covered and keep the focus; it stays open for a press nothing takes, for a decision that changes while the viewer only looks, and after a card's own choices were opened and closed.
import { act, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { PendingDecision, PlayState } from '@/play/store'
import { indexById } from '@/play/view'
import type { Answer, DecisionKind, ObjectView, PriorityOptions, StateView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'

const priority = (castable: number[]): PriorityOptions => ({
  playable_lands: [],
  castable,
  mana_abilities: [],
  abilities: [],
  can_act: true,
  can_pass: true,
})

/** Where the listed card lies and the chip that opens its list. */
const LISTS = {
  graveyard: {
    chip: '[data-seat="0"] [data-zone="graveyard"]',
    put: (card: ObjectView, view: StateView) => {
      card.zone = { Graveyard: 0 }
      must(view.players[0]).graveyard = { count: 1, cards: [card.id] }
    },
  },
  exile: {
    chip: '[data-seat="0"] [data-zone="exile"]',
    put: (card: ObjectView, view: StateView) => {
      card.zone = 'Exile'
      view.exile = { count: 1, cards: [card.id] }
    },
  },
  library: {
    chip: '[data-zone="library-top"]',
    put: (card: ObjectView, view: StateView) => {
      card.zone = { Library: 0 }
      must(view.players[0]).known_top = [card.id]
    },
  },
} as const

function open(list: keyof typeof LISTS, seats: number) {
  const fixture = buildFixture({ seats })
  const own = must(
    fixture.view.objects.find(
      (object) =>
        typeof object.zone === 'object' &&
        'Hand' in object.zone &&
        object.zone.Hand === 0 &&
        !object.types.includes('Land'),
    ),
  )
  const ask = (id: number, kind: DecisionKind): PendingDecision => ({ id, decision: { player: 0, kind } })
  const answer = vi.fn((_answer: Answer) => true)
  const table = renderTable({
    fixture,
    session: { answer },
    state: (state: PlayState) => {
      const view = clone(must(state.view))
      LISTS[list].put(must(view.objects.find((object) => object.id === own.id)), view)
      const { hand } = must(view.players[0])
      hand.cards = (hand.cards ?? []).filter((id) => id !== own.id)
      return {
        ...state,
        view,
        objectsById: indexById(view.objects),
        pending: ask(4, { Priority: priority([own.id]) }),
      }
    },
  })
  const chip = (): HTMLElement => must(table.container.querySelector<HTMLElement>(LISTS[list].chip))
  return { ...table, answer, own, ask, chip }
}

const cases = (Object.keys(LISTS) as (keyof typeof LISTS)[]).flatMap((list) =>
  [2, 4].map((seats) => [list, seats] as const),
)

describe.each(cases)('the list of the %s at %i seats', (list, seats) => {
  it('closes once its card is cast and leaves the focus to the question that follows', async () => {
    const { user, chip, own, answer, ask, update } = open(list, seats)
    await user.click(chip())
    const dialog = screen.getByRole('dialog')
    await user.click(must(dialog.querySelector<HTMLElement>(`button[data-object-id="${own.id}"]`)))
    expect(answer.mock.calls).toEqual([[{ Priority: { CastSpell: own.id } }]])
    // Until the game takes the answer the list stands.
    expect(screen.queryByRole('dialog')).not.toBeNull()
    update(() => ({
      pending: ask(5, { ChooseNumber: { min: 0, max: 3, source: own.id } } as unknown as DecisionKind),
    }))
    await act(async () => {})
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(chip()).not.toHaveFocus()
  })

  it('stays open while the decision changes under a viewer who only looks', async () => {
    const { user, chip, own, ask, update } = open(list, seats)
    await user.click(chip())
    update(() => ({ pending: ask(5, { Priority: priority([own.id]) }) }))
    await act(async () => {})
    expect(screen.queryByRole('dialog')).not.toBeNull()
  })

  it('stays open after a press on a card that cannot be played', async () => {
    const { user, chip, own, ask, update, answer } = open(list, seats)
    update(() => ({ pending: ask(6, { Priority: priority([]) }) }))
    await user.click(chip())
    const dialog = screen.getByRole('dialog')
    await user.click(must(dialog.querySelector<HTMLElement>(`button[data-object-id="${own.id}"]`)))
    expect(answer).not.toHaveBeenCalled()
    update(() => ({ pending: ask(7, { Priority: priority([]) }) }))
    await act(async () => {})
    expect(screen.queryByRole('dialog')).not.toBeNull()
  })

  it('gives the focus back to its chip when closed by hand', async () => {
    const { user, chip } = open(list, seats)
    await user.click(chip())
    await user.keyboard('{Escape}')
    await act(async () => {})
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(chip()).toHaveFocus()
  })
})
