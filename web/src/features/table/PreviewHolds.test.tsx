// Goal: the preview names every other card a card holds or stands for (merged, copied, exiled, attached, paired, chosen) in one form, with what ties it to the card and nothing of a card the viewer may not see; that of a permanent made of several cards (mutate, meld) shows every card in it from the top down with what each gives, on hover, pinned and in each layout; a press on one in a pinned preview shows it large in the picture's place; the text of the cards under a mutated creature's top card is there to read; and a permanent of one card shows none of it.
import { act, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { MergedCardView, ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { holdLine, holdsOf, MOST_LINES, MOST_PICTURES } from './holds'
import type { HoldContext } from './holds'
import { HOLDS_ROW_PX, holdsRoom } from './useHolds'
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

const OTHERS: ObjectView[] = [
  { ...held(10, 'Serra Angel'), exiled_until: 1 },
  held(11, 'Counterspell'),
  held(12, ''),
  { ...held(13, 'Rancor'), gives: { power: 2, keywords: ['Trample'] } },
  { ...held(14, 'Vow of Duty', 1), gives: { power: 2, toughness: 2, rules: ['CantAttackYou'] } },
  { ...held(15, 'Vow of Duty', 0), gives: { rules: ['CantAttackYou'] } },
  held(16, 'Grizzly Bears'),
]
const at: HoldContext = {
  name: (seat) => ['Ana', 'Bo'][seat] ?? 'Cy',
  viewer: 0,
  card: (id) => OTHERS.find((one) => one.id === id),
}

function held(id: number, name: string, controller = 0): ObjectView {
  return {
    id,
    name,
    controller,
    owner: controller,
    subtypes: [],
    zone: 'Battlefield',
  } as unknown as ObjectView
}

describe('what a card holds or stands for (pure)', () => {
  const object = (over: Partial<ObjectView>) => ({ ...held(1, 'Gemrazer'), ...over })

  it.each<[string, Partial<ObjectView>, string[]]>([
    ['an ordinary card', {}, []],
    ['a merge of one card', { merged: TWO.slice(0, 1) }, []],
    [
      'a mutated creature, from the top down',
      { merged: THREE },
      [
        'On top: Gemrazer, name, type and size',
        'Under it: Hill Giant, its abilities',
        'Under it: Grizzly Bears, its abilities',
      ],
    ],
    [
      'a melded card, which has the name of neither half',
      { name: 'Brisela', merged: TWO },
      ['Melded: Gemrazer, half of Brisela', 'Melded: Hill Giant, half of Brisela'],
    ],
    ['a copy', { copy: { printed: 'Clone' } }, ['Printed as: Clone, a copy now']],
    ['a token that is a copy', { copy: { of: 16 } }, []],
    [
      'a card exiled until it leaves',
      { exiled_with: [10] },
      ['Exiled with it: Serra Angel, comes back when this leaves'],
    ],
    ['an imprinted card', { exiled_with: [11] }, ['Exiled with it: Counterspell']],
    ['a card the viewer may not see', { exiled_with: [12] }, ['Exiled with it: A face-down card']],
    ['a card that left the view', { exiled_with: [99] }, ['Exiled with it: A face-down card']],
    ['an Aura of its controller', { attachments: [13] }, ['Attached: Rancor, +2/+0, trample']],
    [
      "another player's Aura, which names that player",
      { attachments: [14] },
      ["Attached by Bo: Vow of Duty, +2/+2, can't attack Bo"],
    ],
    [
      "the viewer's Aura",
      { controller: 1, attachments: [15] },
      ["Attached by you: Vow of Duty, can't attack you"],
    ],
    [
      'an Aura on a creature',
      { attached_to: 16, gives: { power: -2, toughness: -2 } },
      ['Attached to: Grizzly Bears, -2/-2'],
    ],
    ['a Curse on the viewer', { attached_player: 0 }, ['Enchants: You']],
    ['a Curse on another player', { attached_player: 1 }, ['Enchants: Bo']],
    ['a chosen permanent', { chosen_object: 16 }, ['Chosen for it: Grizzly Bears']],
    ['a paired creature', { paired_with: 16 }, ['Paired with: Grizzly Bears']],
    [
      'several at once, what it is made of first',
      { attachments: [13], exiled_with: [11], merged: TWO },
      [
        'On top: Gemrazer, name, type and size',
        'Under it: Hill Giant, its abilities',
        'Exiled with it: Counterspell',
        'Attached: Rancor, +2/+0, trample',
      ],
    ],
  ])('is told for %s', (_, over, lines) => {
    expect(holdsOf(object(over), at).map(holdLine)).toEqual(lines)
  })

  it('takes a row of pictures while it fits one, and lines of a bounded number past that', () => {
    const many = (count: number) =>
      holdsOf(object({ exiled_with: Array.from({ length: count }, () => 11) }), at)
    expect(holdsRoom(many(0))).toEqual({ px: 0, lines: [] })
    expect(holdsRoom(many(MOST_PICTURES)).lines).toEqual([])
    expect(holdsRoom(many(MOST_PICTURES + 1)).px).toBe(0)
    expect(holdsRoom(many(40)).lines).toHaveLength(MOST_LINES + 1)
  })
})

describe('the room of the tiles', () => {
  it.each(LAYOUTS)('is taken from the picture alone on %s', (_, width, height) => {
    const fit = previewFit({ left: 100, top: 300, width: 60, height: 84 }, { width, height })
    const picture = pictureOver(fit, [], width, HOLDS_ROW_PX)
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
