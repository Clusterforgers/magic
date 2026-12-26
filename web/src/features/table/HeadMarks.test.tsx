// Goal: a card that another one covers but for its name line says there what its face says lower down, and a card in full view does not say it twice.
import { describe, expect, it } from 'vitest'
import type { ObjectView } from '@/protocol/generated'
import { indexById } from '@/play/view'
import { card, permanent } from '@/test-utils/cards'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { CardRow } from './CardRow'
import { CardStack } from './CardStack'
import { HeadMarks } from './HeadMarks'

const ID = 900
const TAPPED = permanent({ tapped: true }).permanent

function show(ui: React.ReactElement, objects: ObjectView[]) {
  return renderTable({
    ui,
    state: (state) => {
      const view = clone(must(state.view))
      view.objects = [...view.objects, ...objects]
      return { ...state, view, objectsById: indexById(view.objects) }
    },
  }).container
}

const CASES: [string, Partial<ObjectView>, number, string][] = [
  ['nothing to say', {}, 1, ''],
  ['a tapped card', { permanent: TAPPED }, 1, 'Tapped'],
  ['a pile', {}, 3, '×3'],
  ['a tapped pile', { permanent: TAPPED }, 4, 'Tapped ×4'],
  ['counters', { counters: [['charge', 2]] }, 1, '2 charge counters'],
]

describe('HeadMarks', () => {
  it.each(CASES)('says %s', (_name, object, count, said) => {
    const box = show(<HeadMarks id={ID} count={count} />, [card({ ...object, id: ID })])
    const marks = must(box.querySelector('[data-slot="head-marks"]'))
    const words = [...marks.querySelectorAll('[title]')].map((mark) => mark.getAttribute('title'))
    const pile = /×\d+/.exec(marks.querySelector('[data-slot="head-count"]')?.textContent ?? '')?.[0]
    expect([...words, ...(pile === undefined ? [] : [pile])].join(' ')).toBe(said)
  })

  it.each<[string, Partial<ObjectView>, string | null]>([
    ['one mana', {}, null],
    [
      'two mana',
      { activated: [{ cost: '{T}', effect: '', mana: true, ways: [{ mana: ['Green', 'Green'] }] }] },
      'G2',
    ],
    ['no mana now', { activated: [{ cost: '{T}', effect: '', mana: true, ways: [{ mana: [] }] }] }, '0'],
    [
      'two mana, tapped',
      {
        permanent: TAPPED,
        activated: [{ cost: '{T}', effect: '', mana: true, ways: [{ mana: ['Green', 'Green'] }] }],
      },
      null,
    ],
  ])('marks a land whose tap gives %s only where that is not one', (_name, object, said) => {
    const forest = { types: ['Land'], abilities: [{ Mana: { produces: 'Green' } }], ...object }
    const land = card({
      ...(forest as Partial<ObjectView>),
      id: ID,
      permanent: object.permanent ?? permanent({}).permanent,
    })
    const box = show(<HeadMarks id={ID} />, [land])
    expect(box.querySelector('[data-slot="head-mana"]')?.textContent ?? null).toBe(said)
  })

  it.each([
    ['in view beside its count', false, 'G2'],
    ['on the name line of a covered one instead', true, null],
  ])('says what a land of a pile makes: %s', (_name, covered, said) => {
    const ways = [{ mana: ['Green' as const, 'Green' as const] }]
    const lands = [906, 907].map((id) =>
      card({ id, types: ['Land'], activated: [{ cost: '{T}', effect: '', mana: true, ways }] }),
    )
    const stack = <CardStack id={906} members={[906, 907]} count={2} covered={covered} onOpen={() => {}} />
    const strip = show(stack, lands).querySelector('[data-slot="mana-strip"]')
    expect(strip?.textContent ?? null).toBe(said)
  })

  it('stands on every covered card of a fanned pile and on no other', () => {
    const ids = [901, 902, 903, 904, 905]
    const box = show(
      <CardRow
        ids={ids}
        size="compact"
        label="Lands"
        box={{ width: 60, height: 84 }}
        fan={{ pile: 3, head: 20 }}
      />,
      ids.map((id) => card({ id, name: `Land ${id}`, permanent: TAPPED })),
    )
    const covered = [...box.querySelectorAll('li')].map(
      (item) => item.querySelector('[data-slot="head-marks"]') !== null,
    )
    expect(covered).toEqual([true, true, false, true, false])
  })
})
