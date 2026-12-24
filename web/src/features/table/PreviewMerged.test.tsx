// Goal: the preview of a permanent made of several cards (mutate, meld) shows every card in it from the top down with what each gives, on hover, pinned and in each layout; a press on one in a pinned preview shows it large in the picture's place; the text of the cards under a mutated creature's top card is there to read; and a permanent of one card shows none of it.
import { act, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { MergedCardView, ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { MERGED_ROW_PX, mergedParts } from './PreviewMerged'
import { pictureOver, previewFit } from './previewFit'

const original = { width: window.innerWidth, height: window.innerHeight }

function resize(width: number, height: number): void {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height })
}

beforeEach(() => resize(1440, 900))
afterEach(() => resize(original.width, original.height))

const LAYOUTS = [
  ['a wide desktop', 1920, 1080],
  ['a desktop', 1280, 800],
  ['a phone', 390, 844],
  ['a short window', 568, 320],
] as const

const card = (id: number, name: string): MergedCardView => ({
  id,
  name,
  identity: { oracle_id: `merged-${id}` },
})
const TWO = [card(901, 'Gemrazer'), card(902, 'Hill Giant')]
const THREE = [...TWO, card(903, 'Grizzly Bears')]

/** Renders the table with the viewer's first permanent made of `merged` and returns its face. */
function table(merged: MergedCardView[] | undefined, name = 'Gemrazer') {
  const fixture = buildFixture({ seats: 2 })
  const own = must(
    fixture.view.objects.find(
      (object) => object.zone === 'Battlefield' && object.controller === fixture.view.viewer,
    ),
  )
  const objects = fixture.view.objects.map((object) =>
    object.id === own.id && merged !== undefined ? { ...object, name, merged } : object,
  )
  const harness = renderTable({ fixture: { ...fixture, view: { ...fixture.view, objects } } })
  const face = must(harness.container.querySelector<HTMLElement>(`button[data-object-id="${own.id}"]`))
  face.getBoundingClientRect = () => new DOMRect(100, 300, 60, 84)
  return { ...harness, face }
}

async function pinned(merged: MergedCardView[] | undefined, name?: string) {
  const harness = table(merged, name)
  await harness.user.click(harness.face)
  await act(async () => {
    await Promise.resolve()
  })
  return { ...harness, panel: screen.getByTestId('card-preview') }
}

const listOf = (panel: HTMLElement) =>
  within(panel).queryByRole('list', { name: 'Cards merged into this one, from the top' })
const rows = (panel: HTMLElement): (string | null)[] =>
  within(must(listOf(panel)))
    .getAllByRole('listitem')
    .map((item) => item.textContent)

describe('the parts of a merged permanent (pure)', () => {
  const object = (name: string, merged?: MergedCardView[]) => ({ name, merged }) as ObjectView

  it.each([
    ['two cards', TWO, ['On top', 'Under it']],
    ['three cards', THREE, ['On top', 'Under it', 'Under it']],
  ])('are %s from the top down', (_, merged, places) => {
    const parts = mergedParts(object('Gemrazer', merged))
    expect(parts.map((part) => part.card)).toEqual(merged)
    expect(parts.map((part) => part.place)).toEqual(places)
  })

  it('are the two halves of a melded card, which has the name of neither', () => {
    const parts = mergedParts(object('Brisela, Voice of Nightmares', TWO))
    expect(parts.map((part) => part.place)).toEqual(['Melded', 'Melded'])
  })

  it.each([
    ['no merge', undefined],
    ['a merge of one card', TWO.slice(0, 1)],
  ])('are none for %s', (_, merged) => {
    expect(mergedParts(object('Gemrazer', merged))).toEqual([])
  })
})

describe('the room of the merged cards', () => {
  it.each(LAYOUTS)('is taken from the picture alone on %s', (_, width, height) => {
    const fit = previewFit({ left: 100, top: 300, width: 60, height: 84 }, { width, height })
    const picture = pictureOver(fit, [], width, MERGED_ROW_PX)
    expect(picture).toBeLessThanOrEqual(fit.picture)
    expect(picture).toBeGreaterThan(0)
  })
})

describe.each(LAYOUTS)('the preview of a merged permanent on %s', (_, width, height) => {
  beforeEach(() => resize(width, height))

  it.each([
    ['two', TWO],
    ['three', THREE],
  ])('names all %s cards in it and says them once', async (_count, merged) => {
    const { panel } = await pinned(merged)
    const said = rows(panel)
    expect(said).toHaveLength(merged.length)
    merged.forEach(({ name }, at) => expect(said[at]).toContain(name))
    expect(within(panel).queryByText(/merged from/i)).toBeNull()
  })

  it('shows the card that is pressed large, and the top card again', async () => {
    const { panel, user } = await pinned(TWO)
    const [top, under] = within(must(listOf(panel))).getAllByRole('button')
    expect(top).toHaveAttribute('aria-pressed', 'true')
    await user.click(must(under))
    expect(under).toHaveAttribute('aria-pressed', 'true')
    expect(top).toHaveAttribute('aria-pressed', 'false')
    const large = () => panel.querySelector('[data-slot="preview-card"] img[alt="Hill Giant"]')
    expect(large()?.getAttribute('src')).toContain('merged-902')
    await user.click(must(top))
    expect(large()).toBeNull()
  })

  it('shows nothing of it for a permanent of one card', async () => {
    const { panel } = await pinned(undefined)
    expect(listOf(panel)).toBeNull()
  })
})

describe('a hovered preview', () => {
  it('lists the merged cards without buttons, since it takes no pointer', async () => {
    const { face } = table(TWO)
    fireEvent.pointerEnter(face, { pointerType: 'mouse' })
    const panel = await screen.findByTestId('card-preview')
    expect(rows(panel)).toHaveLength(2)
    expect(within(must(listOf(panel))).queryAllByRole('button')).toHaveLength(0)
  })
})
