/** The other questions of a spell the dev table can show: `?prompt=divide`, `divide-three`, `aim-tokens`, `costs`, `costs-gift`, `costs-hand-barred`, `costs-hand-several`, `way-hand-barred`, `way-hand-five`, `x`, `way`, `sacrifice-cost`, `sacrifice-targeted`, `targets-paid`, `steps`, `steps-long`, `steps-stopped`, `unknown-kind`, and `way-hand`, `costs-hand`, `x-hand`, `modes-hand` asked by the last card of the hand, as a live table asks them. */
import type { PendingDecision } from '@/play/store'
import type {
  AnnouncedStep,
  CostsTotal,
  DecisionKind,
  ManaCost,
  ObjectId,
  OptionalCost,
  Target,
} from '@/protocol/generated'
import { SEAT_BASE } from '../prompt/costsText'
import { creaturesOf, opponents, ownSpell } from './effectPrompts'
import type { Fixture } from './fixture'

/** Builds the decision the viewer of a fixture faces. */
type DevPrompt = (fixture: Fixture) => PendingDecision

const object = (id: ObjectId): Target => ({ Object: { id, counter: 0 } })

/** A decision of the viewer's, as decision 1. */
const decision = ({ view }: Fixture, kind: DecisionKind): PendingDecision => ({
  id: 1,
  decision: { player: view.viewer, kind },
})

/** The viewer's spell divides 3 damage between an opponent and the first creature that opponent controls. */
const divide: DevPrompt = (fixture) => {
  const { view } = fixture
  const [foe] = opponents(view)
  const [creature] = foe === undefined ? [] : creaturesOf(view, foe)
  const among: Target[] = [
    ...(creature === undefined ? [] : [object(creature.id)]),
    ...(foe === undefined ? [] : [{ Player: foe } satisfies Target]),
  ]
  return decision(fixture, {
    DivideAmount: {
      source: ownSpell(view)?.id ?? 0,
      total: 3,
      among,
      text: 'Divide 3 damage among the targets.',
      can_cancel: true,
    },
  })
}

/** Two hundred tokens that enter attacking, shared among the opponents and a permanent of one of them. */
const aimTokens: DevPrompt = (fixture) => {
  const { view } = fixture
  const seats = opponents(view)
  const [walker] = seats.flatMap((seat) => creaturesOf(view, seat))
  return decision(fixture, {
    DivideAmount: {
      source: ownSpell(view)?.id ?? 0,
      total: 200,
      among: [
        ...seats.map((seat) => ({ Player: seat }) satisfies Target),
        ...(walker === undefined ? [] : [object(walker.id)]),
      ],
      text: 'Choose how many of the 200 Goblin tokens attack each.',
      aimed: { name: 'Goblin', power: 1 },
    },
  })
}

/** The same spell with six damage among three of the opponents' creatures. */
const divideThree: DevPrompt = (fixture) => {
  const { view } = fixture
  const among = opponents(view)
    .flatMap((seat) => creaturesOf(view, seat))
    .slice(0, 3)
    .map((creature) => object(creature.id))
  return decision(fixture, {
    DivideAmount: {
      source: ownSpell(view)?.id ?? 0,
      total: 6,
      among,
      text: 'Divide 6 damage among up to three target creatures.',
      can_cancel: true,
    },
  })
}

const KICKERS: OptionalCost[] = [
  { index: 0, label: 'Kicker {2}{R}' },
  { index: 1, label: 'Buyback {3}' },
]

const red = (generic: number, times: number): ManaCost => [
  ...(generic === 0 ? [] : [{ Generic: generic }]),
  ...Array.from({ length: times }, () => ({ Colored: 'Red' }) as const),
]

/** What a spell for {R} costs with each set of `KICKERS`. */
const TOTALS: CostsTotal[] = [
  { costs: [], mana: red(0, 1) },
  { costs: [0], mana: red(2, 2) },
  { costs: [1], mana: red(3, 1) },
  { costs: [0, 1], mana: red(5, 2) },
]

/** The viewer's spell has a kicker and a buyback to pay for, and can be taken back. */
const costs: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseCosts: {
      source: ownSpell(fixture.view)?.id ?? 0,
      optional: KICKERS,
      totals: TOTALS,
      can_cancel: true,
    },
  })

/** Two Arcane cards of the hand that may be spliced onto the viewer's spell (CR 702.47). */
const costsSplice: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseCosts: {
      source: ownSpell(fixture.view)?.id ?? 0,
      optional: [
        { index: 0, label: 'Splice Glacial Ray {1}{R}' },
        { index: 1, label: 'Splice Torrent of Stone {4}{R}' },
      ],
      can_cancel: true,
    },
  })

/** A kicker and a gift that can be promised to each opponent; the engine accepts one gift. */
const costsGift: DevPrompt = (fixture) => {
  const gifts = opponents(fixture.view).map((seat): OptionalCost => ({
    index: SEAT_BASE + seat,
    label: `Gift a card to player ${seat + 1}`,
  }))
  return decision(fixture, {
    ChooseCosts: {
      source: ownSpell(fixture.view)?.id ?? 0,
      optional: [KICKERS[0] as OptionalCost, ...gifts],
      can_cancel: true,
    },
  })
}

/** The viewer's spell asks for its X, up to 5, and can be taken back. */
const x: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseNumber: {
      source: ownSpell(fixture.view)?.id ?? 0,
      min: 0,
      max: 5,
      text: 'Choose a value for X.',
      can_cancel: true,
    },
  })

/** The viewer's spell asks for an X paid in life, up to all of it: more numbers than a row holds. */
const xWide: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseNumber: {
      source: ownSpell(fixture.view)?.id ?? 0,
      min: 0,
      max: 40,
      text: 'Choose X: pay X life; all creatures get -X/-X until end of turn.',
      can_cancel: true,
    },
  })

/** The viewer's spell with an X still to come asks how often to kick it: six lands pay for both. */
const kicksBeforeX: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseNumber: {
      source: ownSpell(fixture.view)?.id ?? 0,
      min: 0,
      max: 4,
      text: 'Choose how many times to pay Multikicker {1}.',
      can_cancel: true,
      x_left: [4, 3, 2, 1, 0],
    },
  })

/** The kicks took the mana: the X of the viewer's spell is 0. */
const xHeld: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseNumber: {
      source: ownSpell(fixture.view)?.id ?? 0,
      min: 0,
      max: 0,
      text: 'X is 0: no mana is left for it.',
      can_cancel: true,
    },
  })

/** The viewer's spell with an X still to come asks for its kicker. */
const kickerBeforeX: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseCosts: {
      source: ownSpell(fixture.view)?.id ?? 0,
      optional: [{ index: 0, label: 'Kicker {2}{R}' }],
      can_cancel: true,
      x_left: [
        { costs: [], x: 5 },
        { costs: [0], x: 2 },
      ],
    },
  })

/** The viewer's spell asks which of two ways to cast it, and can be taken back. */
const way: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseOption: {
      source: ownSpell(fixture.view)?.id ?? 0,
      options: [{ Label: 'Mana cost {1}{R}' }, { Label: 'Overload {4}{R}{R}' }],
      text: 'Choose how to cast it.',
      can_cancel: true,
    },
  })

/** The last card of the viewer's hand, which its owner is casting. */
const inHand = ({ view }: Fixture): ObjectId =>
  view.objects.findLast(
    (one) => typeof one.zone === 'object' && 'Hand' in one.zone && one.zone.Hand === view.viewer,
  )?.id ?? 0

/** `prompt` asked by the last card of the hand. */
const fromHand =
  (prompt: DevPrompt): DevPrompt =>
  (fixture) => {
    const { kind } = prompt(fixture).decision
    const [[name, options] = ['', {}]] = Object.entries(kind)
    return decision(fixture, { [name]: { ...options, source: inHand(fixture) } } as DecisionKind)
  }

/** One kicker, the plainest extra cost. */
const oneCost: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseCosts: { source: 0, optional: KICKERS.slice(0, 1), totals: TOTALS.slice(0, 2), can_cancel: true },
  })

/** The same kicker with too little mana for it: it stands barred beside the plain cast. */
const costBarred: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseCosts: {
      source: 0,
      optional: [],
      barred: [
        {
          index: 0,
          label: 'Kicker {2}{R}',
          why: { Mana: { cost: red(2, 2), at_hand: 2 } },
          short: [{ Generic: 2 }],
        },
      ],
      totals: TOTALS.slice(0, 2),
      can_cancel: true,
    },
  })

/** A kicker that can be paid among costs that cannot: too little mana, and nothing to sacrifice. */
const costsBarred: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseCosts: {
      source: 0,
      optional: KICKERS.slice(0, 1),
      barred: [
        {
          index: 1,
          label: 'Buyback {3}',
          why: { Mana: { cost: red(3, 1), at_hand: 3 } },
          short: [{ Generic: 1 }],
        },
        {
          index: 2,
          label: 'Bargain',
          why: { Part: { needs: 'Sacrifice an artifact, enchantment, or token' } },
        },
      ],
      totals: TOTALS.slice(0, 2),
      can_cancel: true,
    },
  })

/** `count` ways to cast, all but one barred for its mana, the one that can be chosen last. */
const waysBarred =
  (count: number): DevPrompt =>
  (fixture) =>
    decision(fixture, {
      ChooseOption: {
        source: 0,
        options: [{ Label: 'Evoke {1}{B}' }],
        barred: Array.from({ length: count - 1 }, (_, at) => ({
          at,
          option: { Label: at === 0 ? '{4}{B}' : `Way ${at + 1} {${at + 4}}{B}` },
          why: { Mana: { cost: [{ Generic: at + 4 }, { Colored: 'Black' } as const], at_hand: 2 } },
          short: [{ Generic: at + 3 }],
        })),
        text: 'Choose how to cast it.',
        can_cancel: true,
      },
    })

/** Two of four modes. */
const modes: DevPrompt = (fixture) =>
  decision(fixture, {
    ChooseMode: {
      source: 0,
      min: 2,
      max: 2,
      repeat: false,
      modes: [
        'Counter target spell.',
        'Return target permanent to its owner’s hand.',
        'Tap all creatures your opponents control.',
        'Draw a card.',
      ].map((label, index) => ({ index, label })),
      can_cancel: true,
    },
  })

/** An ability of the viewer's first creature asks for a creature to sacrifice as its cost, and can be taken back. */
const sacrificeCost: DevPrompt = (fixture) => {
  const own = creaturesOf(fixture.view, fixture.view.viewer)
  return decision(fixture, {
    ChooseCards: {
      source: own[0]?.id ?? 0,
      from: own.slice(0, 3).map((creature) => creature.id),
      min: 1,
      max: 1,
      text: 'Sacrifice a creature.',
      can_cancel: true,
    },
  })
}

/** The same sacrifice after the ability's target was chosen: the first creature offered is that target. */
const sacrificeTargeted: DevPrompt = (fixture) => {
  const own = creaturesOf(fixture.view, fixture.view.viewer)
  const from = own.slice(0, 3).map((creature) => creature.id)
  return decision(fixture, {
    ChooseCards: {
      source: own[3]?.id ?? own[0]?.id ?? 0,
      from,
      min: 1,
      max: 1,
      text: 'Sacrifice a creature.',
      can_cancel: true,
      targeted: from.slice(0, 1),
    },
  })
}

/** "Sacrifice a creature: 1 damage to any target" asks its target after the sacrifice of the viewer's first creature. */
const targetsPaid: DevPrompt = (fixture) => {
  const { view } = fixture
  const own = creaturesOf(view, view.viewer)
  const [foe] = opponents(view)
  const theirs = foe === undefined ? [] : creaturesOf(view, foe).slice(0, 2)
  const sacrificed = own[0]?.id
  return decision(fixture, {
    ChooseTargets: {
      source: own[3]?.id ?? own[1]?.id ?? 0,
      spec: 0,
      legal: [...own.slice(0, 3), ...theirs].map((creature) => object(creature.id)),
      min: 1,
      max: 1,
      can_cancel: true,
      wording: 'any target',
      paid: sacrificed === undefined ? [] : [sacrificed],
    },
  })
}

/** The steps of an announcement as the server sends them: each with the way back to it, up to `closed` without one. */
const stepsOf = (chosen: AnnouncedStep['chose'][], closed = 0): AnnouncedStep[] =>
  chosen.map((chose, index) => ({ ...(index < closed ? {} : { back: index }), chose }))

/** The viewer's spell asks its targets after `chosen` was answered. */
const targetsAfter =
  (chosen: (among: Target[]) => AnnouncedStep['chose'][], closed = 0): DevPrompt =>
  (fixture) => {
    const { view } = fixture
    const source = ownSpell(view)
    const among = opponents(view)
      .flatMap((seat) => creaturesOf(view, seat))
      .slice(0, 3)
      .map((creature) => object(creature.id))
    const asked = decision(fixture, {
      ChooseTargets: {
        source: source?.id ?? 0,
        spec: 0,
        legal: among,
        min: 1,
        max: 1,
        can_cancel: true,
        wording: 'target creature',
      },
    })
    const steps = stepsOf(chosen(among), closed)
    return {
      ...asked,
      asking: { stack: source?.id ?? 0, source: source?.id ?? 0, name: source?.name ?? '', steps },
    }
  }

/** Two answers were given: the way to cast it and X. */
const steps = targetsAfter(() => [{ Option: { Label: 'Mana cost {X}{R}' } }, { X: 3 }])

/** Every kind of answer was given, more than a phone has room for. */
const stepsLong = targetsAfter((among) => [
  { Option: { Label: 'Overload {4}{R}{R}' } },
  { Costs: ['Kicker {2}{R}', 'Buyback {3}'] },
  { Costs: [] },
  { Times: { cost: 'Multikicker {2}', times: 2 } },
  { Modes: ['Destroy target artifact.', 'Draw two cards.'] },
  { X: 3 },
  { Number: 7 },
  { Targets: among.slice(0, 2) },
  { Targets: [] },
  { Shares: among.slice(0, 2).map((target, index): [Target, number] => [target, index + 1]) },
  { Cards: { cards: [], text: 'Sacrifice a creature.' } },
])

/** The first two of three answers have no way back: a card was drawn after them. */
const stepsStopped = targetsAfter(
  () => [{ Option: { Label: 'Mana cost {X}{R}' } }, { X: 3 }, { Costs: ['Kicker {2}{R}'] }],
  2,
)

/** A decision of a kind this client does not know, as a newer server could send: the generic prompt answers it. */
const unknownKind: DevPrompt = (fixture) =>
  decision(fixture, { Frobnicate: { source: ownSpell(fixture.view)?.id ?? 0 } } as unknown as DecisionKind)

/** The decisions by their `?prompt=` name; the viewer is not the active seat. */
export const ANNOUNCE_PROMPTS: Record<string, DevPrompt> = {
  divide,
  'divide-three': divideThree,
  'aim-tokens': aimTokens,
  costs,
  'costs-gift': costsGift,
  'costs-splice': costsSplice,
  x,
  way,
  'way-hand': fromHand(way),
  'costs-hand': fromHand(oneCost),
  'costs-hand-barred': fromHand(costBarred),
  'costs-hand-several': fromHand(costsBarred),
  'way-hand-barred': fromHand(waysBarred(2)),
  'way-hand-five': fromHand(waysBarred(5)),
  'x-hand': fromHand(x),
  'x-kicks': kicksBeforeX,
  'x-wide': xWide,
  'x-held': xHeld,
  'x-kicker': kickerBeforeX,
  'modes-hand': fromHand(modes),
  'sacrifice-cost': sacrificeCost,
  'sacrifice-targeted': sacrificeTargeted,
  'targets-paid': targetsPaid,
  steps,
  'steps-long': stepsLong,
  'steps-stopped': stepsStopped,
  'unknown-kind': unknownKind,
}
