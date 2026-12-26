// Goal: this seat's decision brings its card marks in the store update that brings it and an answer takes them away in its own: a priority decision opens with the marks and notes its prompt draws, whatever it offers, so the table commits it with no nested update and no frame of stale marks; every other kind that marks cards opens with the marks its prompt keeps, a kind that marks none takes the last ones away, and a prompt that leaves takes away only the marks and notes it wrote.
import { act } from '@testing-library/react'
import { Profiler } from 'react'
import type { ProfilerOnRenderCallback } from 'react'
import { describe, expect, it, vi } from 'vitest'
import type { PlayState } from '@/play/store'
import type { DecisionKind, ObjectId, ObjectView, PriorityOptions } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { decisionFor } from '@/test-utils/decisions'
import { source } from '@/test-utils/mana'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from '../dev/fixture'
import { GameTable } from '../GameTable'
import { createMarksStore, NO_MARKS, NO_NOTES } from './marks'
import type { CardMarks } from './marks'
import { followDecisions } from './opening'

const fixture = buildFixture({ seats: 2 })
const objects = fixture.view.objects
const inHand = (object: ObjectView): boolean =>
  typeof object.zone === 'object' && 'Hand' in object.zone && object.zone.Hand === 0
const mine = objects.filter((object) => object.zone === 'Battlefield' && object.controller === 0)
const land = must(mine.find((object) => object.types.includes('Land')))
const creature = must(mine.find((object) => object.types.includes('Creature')))
const spell = must(objects.find((object) => inHand(object) && !object.types.includes('Land')))
const options = (over: Partial<PriorityOptions>): PriorityOptions => ({
  playable_lands: [],
  castable: [],
  mana_abilities: [],
  can_act: true,
  can_pass: true,
  ...over,
})
const priority = (given: PriorityOptions): DecisionKind => ({ Priority: given })

/** The table of seat 0 in a Profiler that keeps the phase of each commit and the marks the page showed after it. */
function renderProfiled() {
  const commits: { phase: string; marks: Map<ObjectId, string> }[] = []
  const onRender: ProfilerOnRenderCallback = (_id, phase) => {
    const marks = new Map<ObjectId, string>()
    for (const card of document.querySelectorAll<HTMLElement>('button[data-object-id][data-highlight]'))
      marks.set(Number(card.dataset['objectId']), card.dataset['highlight'] ?? '')
    commits.push({ phase, marks })
  }
  const table = renderTable({
    fixture,
    ui: (
      <Profiler id="table" onRender={onRender}>
        <GameTable />
      </Profiler>
    ),
  })
  /** Applies `change` to the store and returns what each commit it set off showed. */
  const step = (change: Partial<PlayState>) => {
    commits.length = 0
    act(() => table.store.setState(change))
    return [...commits]
  }
  const ask = (id: number, kind: DecisionKind) => step({ pending: { id, decision: { player: 0, kind } } })
  return { ...table, step, ask }
}

describe('a priority decision', () => {
  it.each<[string, PriorityOptions, ObjectId, string]>([
    ['offers nothing', options({ can_act: false }), land.id, 'dimmed'],
    ['offers a spell', options({ castable: [spell.id] }), spell.id, 'legal'],
    ['offers mana', options({ mana_abilities: [source(land.id, 'G')] }), land.id, 'legal'],
    [
      'offers an ability',
      options({ abilities: [{ object: creature.id, ability: 0 }] }),
      creature.id,
      'legal',
    ],
    ['offers to undo mana', options({ undo_mana: [{ source: land.id }] }), land.id, 'legal'],
  ])(
    'that %s draws its marks in its first commit, with no nested one, and the answer takes them in its own',
    (_case, given, card, mark) => {
      const { ask, step } = renderProfiled()
      const asked = ask(4, priority(given))
      expect(asked.map((commit) => commit.phase)).not.toContain('nested-update')
      expect(must(asked[0]).marks.get(card)).toBe(mark)
      const answered = step({ pending: null })
      expect(answered.map((commit) => commit.phase)).toEqual(['update'])
      expect(must(answered[0]).marks.size).toBe(0)
    },
  )

  it('that follows another unanswered draws its own marks in its first commit', () => {
    const { ask } = renderProfiled()
    ask(4, priority(options({ castable: [spell.id] })))
    const next = ask(5, priority(options({ mana_abilities: [source(land.id, 'G')] })))
    expect(next.map((commit) => commit.phase)).not.toContain('nested-update')
    expect([must(next[0]).marks.get(spell.id), must(next[0]).marks.get(land.id)]).toEqual(['dimmed', 'legal'])
  })
})

const theirs = objects.filter((object) => object.zone === 'Battlefield' && object.controller === 1)
const foe = must(theirs.find((object) => object.types.includes('Creature')))
const lands = mine.filter((object) => object.types.includes('Land'))
const [forest, island] = [must(lands[0]), must(lands[1])]
const pays = (over: object): DecisionKind => {
  const { kind } = decisionFor('PayMana')
  if (!('PayMana' in kind)) throw new Error('no payment')
  const sources = [source(forest.id, 'G'), source(island.id, 'U')]
  return { PayMana: { ...kind.PayMana, spell: spell.id, sources, auto_available: true, ...over } }
}
const proposal = {
  taps: [{ object: forest.id, ability: 0 }],
  pool: [],
  life: 0,
}

describe('a decision that marks cards', () => {
  it.each<[string, DecisionKind, Partial<Record<number, string>>]>([
    [
      'targets',
      {
        ChooseTargets: {
          source: spell.id,
          spec: 0,
          legal: [{ Object: { id: foe.id, counter: 0 } }],
          min: 1,
          max: 1,
          can_cancel: true,
        },
      },
      { [foe.id]: 'legal', [land.id]: 'dimmed' },
    ],
    [
      'attackers',
      { DeclareAttackers: { attackers: [{ object: creature.id, defenders: [{ Player: 1 }] }] } },
      { [creature.id]: 'legal', [land.id]: 'dimmed' },
    ],
    [
      'blockers',
      { DeclareBlockers: { blockers: [{ object: creature.id, can_block: [foe.id] }] } },
      { [creature.id]: 'legal', [land.id]: 'dimmed' },
    ],
    ['a payment', pays({}), { [forest.id]: 'legal', [island.id]: 'legal', [creature.id]: 'dimmed' }],
    [
      'a payment the game laid out',
      pays({ proposal }),
      { [forest.id]: 'selected', [island.id]: 'legal', [creature.id]: 'dimmed' },
    ],
    [
      'cards',
      { ChooseCards: { source: spell.id, from: [creature.id, foe.id], min: 1, max: 2 } },
      { [creature.id]: 'legal', [foe.id]: 'legal', [land.id]: 'dimmed' },
    ],
    [
      'cards within a total',
      { ChooseCards: { source: spell.id, from: [creature.id, foe.id], min: 0, max: 0 } },
      { [creature.id]: 'dimmed', [land.id]: 'dimmed' },
    ],
    ['a discard', { Discard: { hand: [spell.id], count: 1 } }, { [spell.id]: 'legal', [land.id]: 'dimmed' }],
    [
      'cards for the bottom',
      { BottomCards: { hand: [spell.id], count: 1 } },
      { [spell.id]: 'legal', [land.id]: 'dimmed' },
    ],
    [
      'damage',
      { AssignDamage: { attacker: creature.id, power: 2, blockers: [foe.id] } },
      { [foe.id]: 'legal' },
    ],
    [
      'shares',
      {
        DivideAmount: {
          source: spell.id,
          total: 2,
          among: [{ Player: 1 }, { Object: { id: foe.id, counter: 0 } }],
        },
      },
      { [foe.id]: 'legal' },
    ],
    ['a number', decisionFor('ChooseNumber').kind, {}],
  ])(
    'of %s draws its marks in its first commit, and its prompt changes none of them',
    (_what, kind, want) => {
      const { ask, step } = renderProfiled()
      ask(4, priority(options({ castable: [spell.id] })))
      const asked = ask(5, kind)
      const first = must(asked[0]).marks
      for (const [id, mark] of Object.entries(want)) expect([id, first.get(Number(id))]).toEqual([id, mark])
      expect(first.size === 0).toBe(Object.keys(want).length === 0)
      for (const commit of asked) expect(commit.marks).toEqual(first)
      expect(must(step({ pending: null })[0]).marks.size).toBe(0)
    },
  )
})

describe('following the decisions', () => {
  const marks = (...entries: [ObjectId, 'legal' | 'dimmed'][]): CardMarks => new Map(entries)

  it('opens a priority decision with its marks, a kind that marks no card with none, and drops them on an answer', () => {
    const table = renderTable({ fixture, ui: <></> })
    const store = createMarksStore()
    const open = vi.spyOn(store, 'open')
    const stop = followDecisions(store, table.store)
    open.mockClear()
    act(() => table.store.setState({ pending: { id: 7, decision: decisionFor('Priority') } }))
    expect(store.markOf(land.id)).toBe('dimmed')
    act(() => table.store.setState({ pending: { id: 8, decision: decisionFor('ChooseNumber') } }))
    expect(store.markOf(land.id)).toBeUndefined()
    act(() => table.store.setState({ pending: null }))
    expect(open).toHaveBeenCalledTimes(3)
    stop()
    act(() => table.store.setState({ pending: { id: 9, decision: decisionFor('Priority') } }))
    expect(open).toHaveBeenCalledTimes(3)
  })

  it.each([
    ['marks the cards of a question it finds open', false, 1, 'dimmed'],
    ['leaves a prompt that was there first its marks', true, 0, 'legal'],
  ] as const)('%s', (_what, taken, opened, mark) => {
    const table = renderTable({ fixture, ui: <></> })
    act(() => table.store.setState({ pending: { id: 7, decision: decisionFor('Priority') } }))
    const store = createMarksStore()
    if (taken) store.publish(marks([land.id, 'legal']), vi.fn(), false)
    const open = vi.spyOn(store, 'open')
    followDecisions(store, table.store)()
    expect(open).toHaveBeenCalledTimes(opened)
    expect(store.markOf(land.id)).toBe(mark)
  })

  it('lets a prompt that leaves take away only the marks and notes it wrote', () => {
    const store = createMarksStore()
    const first = vi.fn()
    const second = vi.fn()
    store.publish(marks([1, 'legal']), first, false)
    store.publishNotes(new Map([[1, { words: 'one' }]]), 'first')
    store.publish(marks([2, 'legal']), second, false)
    store.publishNotes(new Map([[2, { words: 'two' }]]), 'second')
    store.clear(first)
    store.clearNotes('first')
    expect([store.markOf(2), store.noteOf(2)?.words]).toEqual(['legal', 'two'])
    store.open({ marks: marks([3, 'dimmed']), notes: NO_NOTES, toggles: false })
    store.clear(second)
    store.clearNotes('second')
    expect([store.markOf(3), store.noteOf(2)]).toEqual(['dimmed', undefined])
    store.clear()
    expect(store.markOf(3)).toBeUndefined()
    store.open({ marks: NO_MARKS, notes: NO_NOTES, toggles: false })
    store.select(3)
    expect(second).not.toHaveBeenCalled()
  })
})
