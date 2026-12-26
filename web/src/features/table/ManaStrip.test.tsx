/** Goal: an untapped permanent whose tap gives other than one mana wears a quiet mark with the number, whoever holds it, and nothing else does (a land that makes one, a tapped land, a card in a hand); the card preview says the mana of any permanent in symbols and words, and who makes how much where others add to it. */
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { GameTable } from '@/features/table/GameTable'
import { TableOptionsContext } from '@/features/table/tableOptions'
import type { ActivatedView, ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { fixtureGame } from './dev/devGame'

/** A tap for two green mana, one of them by the arena. */
const DOUBLED: ActivatedView = {
  cost: '{T}',
  effect: 'Add {G}.',
  mana: true,
  ways: [{ mana: ['Green', 'Green'], by: [{ name: 'Overflowing Mana', more: 1, mana: ['Green'] }] }],
}

/** The table of two, each land that `doubled` names giving two mana. */
function open(doubled: (object: ObjectView) => boolean = () => false): ObjectView[] {
  const game = fixtureGame({ seats: 2 })
  const { store } = game.session
  const view = must(store.getState().view)
  const objects = view.objects.map((object) =>
    object.zone === 'Battlefield' && object.types.includes('Land') && doubled(object)
      ? { ...object, activated: [DOUBLED] }
      : object,
  )
  store.setState({
    view: { ...view, objects },
    objectsById: Object.fromEntries(objects.map((object) => [object.id, object])),
  })
  render(
    <GameContext value={game}>
      <TableOptionsContext value={{}}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  return objects
}
const card = (id: number): HTMLElement | null =>
  document.querySelector<HTMLElement>(`button[data-object-id="${id}"]`)
const mark = (id: number): HTMLElement | null => card(id)?.querySelector('[data-slot="mana-strip"]') ?? null

describe('the mark of a permanent that makes other than one mana', () => {
  it('is on no land that makes one', () => {
    const objects = open()
    const lands = objects.filter((object) => object.types.includes('Land') && card(object.id) !== null)
    expect(lands.length).toBeGreaterThan(4)
    for (const land of lands) expect(mark(land.id), land.name).toBeNull()
  })

  it('is on every untapped land that makes two, of any seat, and on no tapped one', () => {
    const objects = open(() => true)
    const lands = objects.filter(
      (object) => object.zone === 'Battlefield' && object.types.includes('Land') && card(object.id) !== null,
    )
    const seats = new Set<number>()
    for (const land of lands) {
      if (land.permanent?.tapped === true) expect(mark(land.id), land.name).toBeNull()
      else {
        expect(must(mark(land.id))).toHaveTextContent('2')
        // The card's own name and the preview say it, so the mark is only for the eye.
        expect(mark(land.id)).toHaveAttribute('aria-hidden', 'true')
        seats.add(land.controller)
      }
    }
    expect(seats.size).toBe(2)
  })
})

describe('the preview of a permanent that makes mana', () => {
  const read = async (object: ObjectView): Promise<HTMLElement> => {
    await userEvent.setup().hover(must(card(object.id)))
    const preview = await screen.findByTestId('card-preview')
    return must(preview.querySelector<HTMLElement>('[data-slot="preview-mana"]'))
  }
  const land = (objects: readonly ObjectView[]): ObjectView =>
    must(
      objects.find(
        (object) =>
          object.zone === 'Battlefield' &&
          object.types.includes('Land') &&
          object.permanent?.tapped === false &&
          card(object.id) !== null,
      ),
    )

  it('says the one mana of a land', async () => {
    const object = land(open())
    const line = await read(object)
    const produced = object.abilities.flatMap((ability) =>
      'Mana' in ability ? [ability.Mana.produces.toLowerCase()] : [],
    )
    expect(within(line).getByRole('img')).toHaveAccessibleName(produced.join(' or '))
    expect(line).toHaveTextContent(/^Makes/)
    expect(line.querySelector('[data-slot="preview-mana-by"]')).toBeNull()
  })

  it('says whose the second one is', async () => {
    const line = await read(land(open(() => true)))
    expect(within(line).getByRole('img')).toHaveAccessibleName('2 green')
    expect(line).toHaveTextContent('One of its own, one by Overflowing Mana')
  })
})
