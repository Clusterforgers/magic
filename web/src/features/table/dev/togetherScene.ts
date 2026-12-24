/**
 * The questions that hold several answers on the dev table (`docs/ui-design.md`, Flows of several steps, rule 7):
 * `?prompt=targets-shares` (targets that divide damage), `mana-mix` (several mana of two colors) and `each-card` (one
 * yes or no for each of the viewer's creatures).
 */
import type { PendingDecision } from '@/play/store'
import type { AsOne, DecisionKind, Target } from '@/protocol/generated'
import { creaturesOf, opponents, ownSpell } from './effectPrompts'
import type { Fixture } from './fixture'

/** `kind` asked by the viewer's spell; the questions of a run say so (`asOne`). */
function asked({ view }: Fixture, kind: (source: number) => DecisionKind, asOne?: AsOne): PendingDecision {
  const spell = ownSpell(view)
  const source = spell?.id ?? 0
  return {
    id: 1,
    decision: { player: view.viewer, kind: kind(source) },
    ...(asOne === undefined
      ? {}
      : { asking: { stack: source, resolving: true, source, name: spell?.name ?? '', as_one: asOne } }),
  }
}

/** The viewer's spell divides 4 damage among the creatures of the opponents and the opponents themselves. */
function shares(fixture: Fixture): PendingDecision {
  const { view } = fixture
  const seats = opponents(view)
  const creatures = seats.flatMap((seat) => creaturesOf(view, seat)).slice(0, 8)
  const legal: Target[] = [
    ...creatures.map(({ id }) => ({ Object: { id, counter: 0 } })),
    ...seats.map((seat) => ({ Player: seat })),
  ]
  return asked(fixture, (source) => ({
    ChooseTargets: {
      source,
      spec: 0,
      legal,
      min: 1,
      max: 4,
      can_cancel: true,
      wording: 'any number of targets',
      divide: {
        total: 4,
        text: 'Divide 4 damage among the targets.',
        lethal: [
          ...creatures.map(({ toughness }) => (toughness !== null && toughness <= 4 ? toughness : null)),
          ...seats.map(() => null),
        ],
      },
    },
  }))
}

/** The viewer's spell adds five mana, black or green. */
const manaMix = (fixture: Fixture): PendingDecision =>
  asked(
    fixture,
    (source) => ({
      ChooseOption: {
        source,
        options: [{ Color: 'Black' }, { Color: 'Green' }],
        text: 'Choose a type of mana.',
      },
    }),
    { times: 5 },
  )

/** The viewer pays 4 life or not for each of their creatures. */
function eachCard(fixture: Fixture): PendingDecision {
  const { view } = fixture
  const cards = creaturesOf(view, view.viewer)
    .slice(0, 4)
    .map(({ id }) => id)
  return asked(fixture, (source) => ({ YesNo: { source, text: 'Pay 4 life?' } }), {
    times: cards.length,
    cards,
  })
}

/** The prompts of the scene. */
export const TOGETHER_PROMPTS: Record<string, (fixture: Fixture) => PendingDecision> = {
  'targets-shares': shares,
  'mana-mix': manaMix,
  'each-card': eachCard,
}
