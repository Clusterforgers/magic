/** A table of seat 0 facing a decision (a combat one, or any other), with an answer spy and readers of what the cards show. */
import { screen, waitFor } from '@testing-library/react'
import { vi } from 'vitest'
import { buildFixture } from '@/features/table/dev/fixture'
import type { Fixture } from '@/features/table/dev/fixture'
import { asShown } from '@/play/jointly'
import type { TableOptions } from '@/features/table/tableOptions'
import type {
  Answer,
  AskingView,
  AttackOptions,
  BlockOptions,
  DecisionKind,
  ObjectId,
} from '@/protocol/generated'
import { must } from './batches'
import { renderTable } from './tableHarness'

const fixtures = new Map<number, Fixture>()

/** The fixture of `seats` seats, built once per run. */
export function fixtureOf(seats: number): Fixture {
  let fixture = fixtures.get(seats)
  if (fixture === undefined) {
    fixture = buildFixture({ seats })
    fixtures.set(seats, fixture)
  }
  return fixture
}

/** The creatures `seat` controls on the battlefield, in the order the fixture lists them, untapped ones first. */
export function creaturesOf(fixture: Fixture, seat: number): ObjectId[] {
  const mine = fixture.view.objects.filter(
    (object) =>
      object.zone === 'Battlefield' && object.controller === seat && object.types.includes('Creature'),
  )
  const untapped = mine.filter((object) => object.permanent?.tapped === false)
  return [...untapped, ...mine.filter((object) => !untapped.includes(object))].map((object) => object.id)
}

/** Everything seat 0 holds, keeps in its command zone or controls on the battlefield: what a prompt marks as its own. */
export function ownOf(fixture: Fixture): ObjectId[] {
  const command = fixture.view.players[0]?.command.cards ?? []
  const hand = [...command, ...must(fixture.view.players[0]?.hand.cards)]
  const battlefield = fixture.view.objects.filter(
    (object) => object.zone === 'Battlefield' && object.controller === 0,
  )
  return [...hand, ...battlefield.map((object) => object.id)]
}

/** Options of the combat decision to face. */
export type CombatOptions = { DeclareAttackers: AttackOptions } | { DeclareBlockers: BlockOptions }

/** Renders the table of `seats` seats facing `kind` as decision `id`; every answer goes to a spy that accepts it. */
export function renderCombat(kind: CombatOptions, setup: DecisionSetup = {}) {
  return renderDecision(kind, setup)
}

/** Where a decision is faced: the seats of the table and the decision id. */
export interface DecisionSetup {
  seats?: number
  id?: number
  /** The table to show instead of the fixture of `seats` seats. */
  fixture?: Fixture
  /** What asks the decision, as the server names it. */
  asking?: AskingView
  /** Where the layout starts, such as focus mode. */
  options?: TableOptions
}

/** Renders the table of `seats` seats facing any decision `kind` as decision `id`; every answer goes to a spy that accepts it. */
export function renderDecision(
  kind: DecisionKind,
  { seats = 2, id = 7, fixture = fixtureOf(seats), options, asking }: DecisionSetup = {},
) {
  const answer = vi.fn((_answer: Answer) => true)
  const table = renderTable({
    fixture,
    options,
    session: { answer },
    state: (state) => ({
      ...state,
      pending: {
        id,
        ...asShown({ player: 0, kind }, asking),
        ...(asking === undefined ? {} : { asking }),
      },
    }),
  })
  const root = table.container
  const card = (object: ObjectId): HTMLElement =>
    must(root.querySelector<HTMLElement>(`button[data-object-id="${object}"]`), `card ${object}`)
  const hasCard = (object: ObjectId): boolean =>
    root.querySelector(`button[data-object-id="${object}"]`) !== null
  const marks = (): Map<ObjectId, string> =>
    new Map(
      [...root.querySelectorAll<HTMLElement>('button[data-highlight]')].map((element) => [
        Number(element.getAttribute('data-object-id')),
        must(element.getAttribute('data-highlight')),
      ]),
    )
  const notes = (): Map<ObjectId, string> =>
    new Map(
      [...root.querySelectorAll<HTMLElement>('[data-slot="card-note"]')].map((element) => [
        Number(element.closest('button')?.getAttribute('data-object-id')),
        element.textContent ?? '',
      ]),
    )
  const text = (): string => must(root.querySelector('[data-slot="prompt-text"]')).textContent ?? ''
  const button = (name: string | RegExp): HTMLElement => screen.getByRole('button', { name })
  return { ...table, fixture, answer, card, hasCard, marks, notes, text, button }
}

/** Waits until the button that took the place of "Choose all attackers" takes presses. */
export async function settled(): Promise<void> {
  await waitFor(() => {
    const confirm = screen.getByRole('button', { name: 'Confirm attack' })
    if (confirm.style.pointerEvents === 'none') throw new Error('Confirm attack does not take presses yet')
  })
}
