// Goal: on a phone, upright and on its side, the top item of the stack names its controller and whose card it aims at where more than two play, the dock says its whole effect and names what waits below it in one place whether the seat is passed for or asked, gives way to every other question and stays for who only watches; a wide table keeps the effect on the chip and has no note.
import { fireEvent, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import type { ObjectView } from '@/protocol/generated'
import type { PlayState } from '@/play/store'
import type { Viewport } from './layout'

const UPRIGHT: Viewport = { width: 390, height: 844 }
const SIDE: Viewport = { width: 844, height: 390 }
const WIDE: Viewport = { width: 1400, height: 900 }
const TEXT = 'When this creature enters, exile target creature an opponent controls.'
const SAYS = 'Exile target creature an opponent controls.'

/** Puts an ability of the last seat at the creature of the seat before it on top of the fixture's stack. */
function far(state: PlayState): PlayState {
  const view = must(state.view)
  const last = view.players.length - 1
  const aimed = must(
    view.objects.find(
      (object) =>
        object.zone === 'Battlefield' && object.controller === last - 1 && object.types.includes('Creature'),
    ),
  )
  const top = must(view.stack.cards?.at(-1))
  const ability: ObjectView = {
    ...must(state.objectsById[top]),
    id: 9001,
    controller: last,
    kind: 'Ability',
    name: 'Banisher Priest',
    mana_cost: null,
    source: aimed.id,
    rules_text: TEXT,
    targets: [[{ Object: { id: aimed.id, counter: 0 } }]],
    targets_legal: [[true]],
  }
  const cards = [...must(view.stack.cards), ability.id]
  return {
    ...state,
    view: { ...view, objects: [...view.objects, ability], stack: { count: cards.length, cards } },
    objectsById: { ...state.objectsById, [ability.id]: ability },
  }
}
const slot = (name: string): Element | null => document.querySelector(`[data-slot="${name}"]`)
const table = (seats: number, viewport: Viewport, state = far) =>
  renderTable({ seats, options: { viewport }, state })

describe('the chip of the top item', () => {
  it.each<[string, number, Viewport, string | null, RegExp]>([
    ['four seats on a phone', 4, UPRIGHT, ':', /→ \S+['’]s? /],
    ['six seats on a phone', 6, UPRIGHT, ':', /→ \S+['’]s? /],
    ['four seats on its side', 4, SIDE, ':', /→ \S+['’]s? /],
    ['a duel on a phone', 2, UPRIGHT, null, /→ /],
    ['a wide table', 4, WIDE, null, /→ /],
  ])('names who and whose at %s', (_what, seats, viewport, ends, aims) => {
    table(seats, viewport)
    const who = slot('chip-who')
    if (ends === null) expect(who).toBeNull()
    else expect(must(who).textContent).toMatch(/^\S.*:$/)
    expect(must(slot('chip-targets')).textContent).toMatch(aims)
  })
})

describe('the note in the dock', () => {
  it.each([
    ['a phone', UPRIGHT, true],
    ['a phone on its side', SIDE, true],
    ['a wide table', WIDE, false],
  ] as const)('says the effect and what waits on %s, asked or not', (_what, viewport, noted) => {
    const shown = table(4, viewport)
    for (const pending of [undefined, null]) {
      if (pending === null) shown.update(() => ({ pending }))
      expect(slot('note-says')?.textContent ?? null).toBe(noted ? SAYS : null)
      expect(slot('note-lead') !== null).toBe(noted)
      if (noted) expect(slot('note-lead')?.textContent).toMatch(/^\S+ → \S.*: $/)
      expect(slot('note-next')?.textContent?.startsWith('Then ') ?? false).toBe(noted)
      expect(slot('chip-says') === null).toBe(noted)
    }
  })

  it('leaves whose it is to the chip where only two play', () => {
    table(2, UPRIGHT)
    expect(slot('note-says')?.textContent).toBe(SAYS)
    expect(slot('note-lead')).toBeNull()
  })

  it('stands with the sentence of priority beside the Stops button on a phone', () => {
    table(4, UPRIGHT)
    const sentence = must(document.querySelector('[data-slot="bar-lead-slot"] [data-slot="prompt-text"]'))
    expect(sentence.textContent).not.toBe('')
    expect(document.querySelectorAll('[data-slot="prompt-text"]')).toHaveLength(1)
  })

  it.each([UPRIGHT, SIDE])('gives way to another question', (viewport) => {
    const shown = table(4, viewport)
    shown.update(() => ({ pending: { id: 9, decision: { player: 0, kind: { YesNo: { source: 1 } } } } }))
    expect(slot('stack-note')).toBeNull()
  })

  it('says what cost the viewer something until they choose again, with the sentence of priority beside Stops', () => {
    const shown = table(4, UPRIGHT)
    const seq = (state: PlayState): number => (state.log.at(-1)?.seq ?? 0) + 1
    const cards = { count: 0, cards: [] }
    shown.update((state) => ({ view: { ...must(state.view), stack: cards } }))
    expect(slot('note-cost')).toBeNull()
    shown.update((state) => {
      const spell = must(state.view?.objects.find((object) => object.controller === 1))
      const events = [
        { SpellCast: { player: 1, object: spell.id } },
        { ResolutionBegan: { object: spell.id } },
        { LifeLost: { player: must(state.seat), amount: 3 } },
      ]
      const at = seq(state)
      const added = events.map((event, index) => ({
        ...state.log.at(-1),
        seq: at + index,
        event: { Public: event },
      }))
      return { log: [...state.log, ...added] as PlayState['log'] }
    })
    expect(slot('note-cost')?.textContent).toMatch(/: −3 life\.$/)
    expect(document.querySelectorAll('[data-slot="prompt-text"]')).toHaveLength(1)
    expect(document.querySelector('[data-slot="bar-lead-slot"] [data-slot="prompt-text"]')).not.toBeNull()
    // The question it is read at ends, and the next begins.
    shown.update((state) => ({ pending: { ...must(state.pending), id: must(state.pending).id + 1 } }))
    expect(slot('note-cost')).not.toBeNull()
    shown.update(() => ({ pending: null }))
    expect(slot('note-cost')).toBeNull()
  })

  it('says nothing over an empty stack', () => {
    const shown = table(4, UPRIGHT)
    shown.update((state) => ({ view: { ...must(state.view), stack: { count: 0, cards: [] } } }))
    expect(slot('stack-note')).toBeNull()
    expect(document.querySelector('[data-slot="decision-bar"] [data-slot="prompt-text"]')).not.toBeNull()
  })

  it.each([
    ['a phone', UPRIGHT, true],
    ['a phone on its side, whose dock the sides fill', SIDE, false],
  ] as const)(
    'stays for a player who is out of the game on %s, else on the chip',
    (_what, viewport, noted) => {
      table(4, viewport, (state) => {
        const next = far(state)
        const view = must(next.view)
        const players = view.players.map((player) =>
          player.seat === state.seat ? { ...player, lost: 'ZeroLife' as const } : player,
        )
        return { ...next, pending: null, view: { ...view, players } }
      })
      expect(slot('watching')).not.toBeNull()
      expect(slot('note-says') !== null).toBe(noted)
      expect(slot('chip-says') !== null).toBe(!noted)
    },
  )

  it('opens the Stack tab at a press', () => {
    table(4, UPRIGHT)
    fireEvent.click(must(slot('stack-note')))
    expect(screen.getByRole('tab', { name: /Stack/, selected: true })).toBeVisible()
  })
})
