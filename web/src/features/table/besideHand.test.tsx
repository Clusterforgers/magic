/** Goal: a card you can use from a graveyard or from exile stands beside your hand, marked with its zone, and is played from there; it stays for its turn, never takes room from the hand at any size, and no card without a use, of another zone or on a seat without priority stands there. */
import { screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ObjectView, PriorityOptions, Zone } from '@/protocol/generated'
import { indexById } from '@/play/view'
import { must } from '@/test-utils/batches'
import { card } from '@/test-utils/cards'
import { renderTable } from '@/test-utils/tableHarness'
import type { Beside } from './besideHand'
import { BESIDE_LABEL, besideNow, besideRoom, NONE_BESIDE } from './besideHand'
import { buildFixture } from './dev/fixture'
import { DEV_PROMPTS } from './dev/prompts'
import { dockLayouts } from './handFit'

const NOTHING: PriorityOptions = {
  can_act: true,
  can_pass: true,
  playable_lands: [],
  castable: [],
  mana_abilities: [],
}
const at = (id: number, zone: Zone): ObjectView =>
  card({ id, owner: 0, controller: 0, zone, permanent: null, name: `Card ${id}` })
const objects = Object.fromEntries(
  [
    at(1, { Graveyard: 0 }),
    at(2, 'Exile'),
    at(3, { Hand: 0 }),
    at(4, 'Battlefield'),
    at(5, { Graveyard: 1 }),
    at(6, { Command: 0 }),
  ].map((each) => [each.id, each]),
)

describe('besideNow', () => {
  const ability = (object: number) => ({ object, ability: 0 })
  it.each<[string, Partial<PriorityOptions>, number[]]>([
    ['a cast from any graveyard or exile', { castable: [1, 2, 3, 5, 6] }, [1, 2, 5]],
    ['a land played from exile', { playable_lands: [2] }, [2]],
    ['an ability of a card in the graveyard only', { abilities: [ability(1), ability(4)] }, [1]],
    ['one card with a cast and an ability once', { castable: [1], abilities: [ability(1)] }, [1]],
    ['nothing usable', {}, []],
  ])('holds %s', (_name, over, ids) => {
    expect(besideNow(NONE_BESIDE, 3, { ...NOTHING, ...over }, objects).ids).toEqual(ids)
  })

  it('keeps a card for its turn while it lies there, and comes back unchanged when nothing changed', () => {
    const held = besideNow(NONE_BESIDE, 3, { ...NOTHING, castable: [1, 2] }, objects)
    expect(besideNow(held, 3, undefined, objects)).toBe(held)
    expect(besideNow(held, 3, NOTHING, objects)).toBe(held)
    expect(besideNow(held, 3, NOTHING, { ...objects, 1: at(1, { Hand: 0 }) }).ids).toEqual([2])
    expect(besideNow(held, 4, NOTHING, objects).ids).toEqual([])
  })

  it('lets go of a card that went from the graveyard to exile, unless it can be used from there', () => {
    const held = besideNow(NONE_BESIDE, 3, { ...NOTHING, castable: [1] }, objects)
    const exiled = { ...objects, 1: at(1, 'Exile') }
    expect(besideNow(held, 3, NOTHING, exiled).ids).toEqual([])
    expect(besideNow(held, 3, { ...NOTHING, castable: [1] }, exiled)).toEqual({
      turn: 3,
      ids: [1],
      zones: ['exile'],
    })
  })

  it('sees a card take the place of another', () => {
    const held: Beside = { turn: 3, ids: [1], zones: ['graveyard'] }
    const now = besideNow(held, 3, { ...NOTHING, castable: [2] }, { ...objects, 1: at(1, { Hand: 0 }) })
    expect(now.ids).toEqual([2])
  })
})

describe('besideRoom', () => {
  const cases = [350, 665, 830, 1100].flatMap((width) =>
    [0, 1, 3, 5, 7, 12].flatMap((hand) => [0, 1, 2].map((commanders) => [width, hand, commanders] as const)),
  )
  it.each(cases)(
    'leaves the hand alone in a line of %i px with %i cards and %i commanders',
    (width, hand, commanders) => {
      const layouts = dockLayouts({ width, height: 126, count: hand, commanders })
      const { shown, layout } = besideRoom(layouts, { width, hand, commanders, count: 9 })
      const { box, perRow, gap } = layouts.hand
      const head = layouts.commandWidth ?? 0
      const left = (width - head - (hand === 0 ? 0 : perRow * box.width + (perRow - 1) * gap)) / 2
      const taken = shown * (layout.box.width + layout.gap)
      if (shown > 0) expect(taken).toBeLessThan(left)
      if (layouts.hand.scrolls) expect(shown).toBe(0)
      expect(layout.box.width).toBeLessThanOrEqual(box.width)
    },
  )
})

describe('the dock', () => {
  const room = { width: 0, height: 0 }
  beforeEach(() => {
    vi.spyOn(Element.prototype, 'clientWidth', 'get').mockImplementation(() => room.width)
    vi.spyOn(Element.prototype, 'clientHeight', 'get').mockImplementation(() => room.height)
  })
  afterEach(() => vi.restoreAllMocks())

  function show(zone: Zone, hand: number, asked = true) {
    const fixture = buildFixture({ seats: 2, hand })
    const view = structuredClone(fixture.view)
    view.objects.push(at(8000, zone))
    must(view.players[0]).commanders = undefined
    const withView = { ...fixture, view }
    const pending = must(must(DEV_PROMPTS['priority'])(withView))
    const { kind } = pending.decision
    if (typeof kind === 'object' && 'Priority' in kind)
      kind.Priority = { ...kind.Priority, castable: [8000], abilities: [] }
    return renderTable({
      fixture: withView,
      state: (state) => ({
        ...state,
        view,
        objectsById: indexById(view.objects),
        pending: asked ? pending : null,
      }),
    })
  }
  const beside = () => screen.queryByRole('list', { name: BESIDE_LABEL })

  it.each<[Zone, string]>([
    [{ Graveyard: 0 }, 'in the graveyard'],
    ['Exile', 'in exile'],
  ])('casts a card of %j with one press and says where it is', async (zone, words) => {
    room.width = 830
    room.height = 134
    const { user, session } = show(zone, 3)
    const answer = vi.spyOn(session, 'answer')
    const face = must(beside()?.querySelector<HTMLElement>('button[data-object-id="8000"]'))
    expect(face.getAttribute('aria-label')).toContain(words)
    await user.click(face)
    expect(JSON.stringify(answer.mock.calls)).toContain('{"Priority":{"CastSpell":8000}}')
  })

  it('leaves a full line to the hand, and shows nothing to a seat that is not asked', () => {
    room.width = 350
    room.height = 134
    const { unmount } = show('Exile', 7)
    expect(beside()).toBeNull()
    unmount()
    room.width = 830
    show('Exile', 3, false)
    expect(beside()).toBeNull()
  })
})
