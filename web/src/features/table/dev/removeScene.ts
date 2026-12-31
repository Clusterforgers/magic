/**
 * The dev table's questions of a cost that removes counters from among several permanents: `?prompt=counters` (three of
 * the viewer's creatures), `counters-one` (two kinds on one creature) and `counters-ten` (ten creatures, two of a name).
 */
import type { PendingDecision } from '@/play/store'
import type { CounterKind, CountersOn, ObjectView } from '@/protocol/generated'
import { creaturesOf, ownSpell } from './effectPrompts'
import type { Fixture } from './fixture'

type Held = ObjectView['counters']

const PLUS: CounterKind = '+1/+1'
const SHIELD: CounterKind = { Other: 'shield' }
const CHARGE: CounterKind = { Other: 'charge' }

/** What each creature holds, the viewer's own first and copies of them once those run out. */
const SCENES: Record<string, { total: number; held: readonly Held[] }> = {
  counters: { total: 3, held: [[[PLUS, 4]], [[PLUS, 1]], [[SHIELD, 2]]] },
  'counters-one': {
    total: 2,
    held: [
      [
        [PLUS, 2],
        [SHIELD, 1],
      ],
    ],
  },
  'counters-ten': {
    total: 6,
    held: [
      [[PLUS, 5]],
      [[PLUS, 1]],
      [[SHIELD, 1]],
      [[PLUS, 2]],
      [[CHARGE, 12]],
      [[PLUS, 1]],
      [[PLUS, 3]],
      [
        [PLUS, 1],
        [SHIELD, 1],
      ],
      [[PLUS, 2]],
      [[PLUS, 1]],
    ],
  },
}

/** The viewer's creatures that hold `held`, with copies of theirs under new ids where there are too few. */
function holders(fixture: Fixture, held: readonly Held[]): ObjectView[] {
  const { view } = fixture
  const own = creaturesOf(view, view.viewer)
  const free = Math.max(0, ...view.objects.map((object) => object.id)) + 1
  return held.flatMap((counters, at) => {
    const like = own[at % Math.max(1, own.length)]
    if (like === undefined) return []
    const id = at < own.length ? like.id : free + at
    return [{ ...like, id, attachments: [], counters }]
  })
}

const table =
  (name: string) =>
  (fixture: Fixture): Fixture => {
    const list = holders(fixture, SCENES[name]?.held ?? [])
    const byId = new Map(list.map((object) => [object.id, object]))
    const { view } = fixture
    const known = new Set(view.objects.map((object) => object.id))
    const objects = [
      ...view.objects.map((object) => byId.get(object.id) ?? object),
      ...list.filter((object) => !known.has(object.id)),
    ]
    return { ...fixture, view: { ...view, objects } }
  }

const ask =
  (name: string) =>
  ({ view }: Fixture): PendingDecision => {
    const { total, held } = SCENES[name] ?? { total: 0, held: [] }
    const from = creaturesOf(view, view.viewer)
      .slice(0, held.length)
      .flatMap((object) =>
        (object.counters ?? []).map(([counter, count]): CountersOn => ({ on: object.id, counter, count })),
      )
    return {
      id: 1,
      decision: {
        player: view.viewer,
        kind: {
          RemoveCounters: {
            source: ownSpell(view)?.id ?? 0,
            total,
            from,
            text: `Remove ${total} counters from among creatures you control.`,
            can_cancel: true,
          },
        },
      },
    }
  }

const each = <T>(make: (name: string) => T): Record<string, T> =>
  Object.fromEntries(Object.keys(SCENES).map((name) => [name, make(name)]))

/** The decisions by their `?prompt=` name. */
export const REMOVE_PROMPTS: Record<string, (fixture: Fixture) => PendingDecision> = each(ask)

/** Their tables. */
export const REMOVE_TABLES: Record<string, (fixture: Fixture) => Fixture> = each(table)
