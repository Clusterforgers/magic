/** Decisions the dev table can show: `/dev/table?prompt=<name>`. Add a line to `DEV_PROMPTS` for each new prompt. */
import { teammates } from '@/lib/teams'
import type { PendingDecision } from '@/play/store'
import type {
  AttackOptions,
  AttackTarget,
  BlockOptions,
  DecisionKind,
  Event,
  ManaCost,
  ManaOption,
  MulliganStatus,
  ObjectId,
  ObjectView,
  PayOptions,
  PlayerId,
  PriorityOptions,
  StateView,
  Step,
  YieldUntil,
} from '@/protocol/generated'
import {
  forecastChoiceScene,
  forecastScene,
  sidesAttackScene,
  walkerScene,
  withBlockForecast,
} from './combatScene'
import { abilitiesTable, withAbilities } from './abilityScene'
import { assignBandedDamage, assignDamage } from './damagePrompt'
import { ANNOUNCE_PROMPTS } from './announcePrompts'
import { EFFECT_MOMENTS, EFFECT_PROMPTS } from './effectPrompts'
import type { Fixture } from './fixture'
import { LOOKED_MOMENTS, LOOKED_PROMPTS } from './lookedPrompts'
import { lookTopMoment } from './lookTopScene'
import { withTopCard, withTopCast } from './topCardScene'
import { withBlocked } from './blockedScene'
import { withDetail, withDetailCards } from './detailScene'
import { ASK_PROMPTS, ASK_TABLES } from './askScene'
import { ASKED_PROMPTS, ASKED_TABLES } from './askedClauseScene'
import { LOOP_PROMPTS } from './loopScene'
import { REMOVE_PROMPTS, REMOVE_TABLES } from './removeScene'
import { TOGETHER_PROMPTS } from './togetherScene'
import { TWIN_PROMPTS, TWIN_TABLES } from './twinScene'
import {
  payLotus,
  payLotusSix,
  payLotusTable,
  payCrowd,
  payCrowdHuge,
  payCrowdHugeTable,
  payCrowdTable,
  payCreatureLand,
  payCreatureLandTable,
  payMarks,
  payMarksTable,
  paySources,
  paySourcesTable,
} from './paySources'
import { roomsTable, withRooms } from './roomsScene'
import { cyclingTable, payCycling, withCycling, withCyclingOnly } from './cyclingScene'
import { withProposal } from './payProposal'
import { companionTable, forecastStackTable, stackAbilityTable } from './previewScenes'

/** Builds the decision the viewer of a fixture faces. */
export type DevPrompt = (fixture: Fixture) => PendingDecision

const isLand = (object: ObjectView): boolean => object.types.includes('Land')

/** The viewer's commanders that wait in its command zone. */
const waitingCommanders = (view: StateView): ObjectId[] => {
  const player = view.players[view.viewer]
  const command = player?.command.cards ?? []
  return (player?.commanders ?? []).map((entry) => entry.object).filter((id) => command.includes(id))
}

/**
 * The viewer's second partner went to the graveyard and its owner is asked whether it returns; seat 3 lost to 21
 * commander damage from seat 1's commander.
 */
const commanderReturnTable: DevTable = (fixture) => {
  const { view } = fixture
  const viewer = view.viewer
  const owner = view.players[viewer]
  const id = owner?.commanders?.at(-1)?.object
  if (owner === undefined || id === undefined) return fixture
  const attacker = view.players[1]?.commanders?.[0]?.object
  const players = view.players.map((player) => {
    if (player.seat === viewer) {
      const command = (player.command.cards ?? []).filter((card) => card !== id)
      const graveyard = [...(player.graveyard.cards ?? []), id]
      return {
        ...player,
        command: { count: command.length, cards: command },
        graveyard: { count: graveyard.length, cards: graveyard },
      }
    }
    if (player.seat === 3 && attacker !== undefined) {
      return {
        ...player,
        lost: 'CommanderDamage' as const,
        commander_damage: [
          { commander: attacker, name: view.objects.find((o) => o.id === attacker)?.name ?? '', damage: 21 },
        ],
      }
    }
    return player
  })
  const objects = view.objects.map((object) =>
    object.id === id ? { ...object, zone: { Graveyard: viewer } } : object,
  )
  const shown = withView(fixture, {
    players,
    objects,
    priority: null,
  })
  if (attacker === undefined) return shown
  // What sent it there, which the question says.
  const seq = fixture.log.at(-1)?.seq ?? 0
  const events = [
    { DamageDealt: { source: attacker, target: { Object: id }, amount: 6 } },
    {
      ZoneChanged: {
        object: id,
        from: 'Battlefield',
        to: { Graveyard: viewer },
        cause: { StateBased: { Died: 'LethalDamage' } },
      },
    },
  ] as Event[]
  const told = events.map((event, at) => ({ seq: seq + 1 + at, event: { Public: event } }))
  return { ...shown, log: [...shown.log, ...told] }
}

/** The question the return table asks: the commander in the graveyard, in the engine's words. */
const commanderReturn: DevPrompt = ({ view }) => {
  const id = view.players[view.viewer]?.commanders?.at(-1)?.object ?? 0
  const name = view.objects.find((object) => object.id === id)?.name ?? 'the commander'
  return {
    id: 1,
    decision: {
      player: view.viewer,
      kind: { YesNo: { source: id, text: `Put ${name} into the command zone?`, commander_return: true } },
    },
  }
}

/**
 * Priority over the fixture's stack: the hand's lands may be played, all but the last spell of the hand may be cast
 * and every untapped permanent that makes mana may be tapped. The first non-land mana source gets an invented second
 * ability, since the fixture has none with two, so the choice between abilities can be seen.
 */
const priority: DevPrompt = ({ view }) => {
  const viewer = view.viewer
  const hand = view.objects.filter((object) => view.players[viewer]?.hand.cards?.includes(object.id))
  const spells = hand.filter((object) => !isLand(object))
  const sources = view.objects.filter(
    (object) =>
      object.zone === 'Battlefield' &&
      object.controller === viewer &&
      object.permanent?.tapped === false &&
      object.abilities.length > 0,
  )
  const mana_abilities = sources.flatMap((object): ManaOption[] => {
    const own = object.abilities.flatMap((ability, index): ManaOption[] =>
      'Mana' in ability
        ? [{ source: { object: object.id, ability: index }, produces: ability.Mana.produces }]
        : [],
    )
    const [first] = own
    const invented = !isLand(object) && object === sources.find((source) => !isLand(source))
    return invented && first !== undefined
      ? [...own, { source: { object: object.id, ability: first.source.ability + 1 }, produces: 'Red' }]
      : own
  })
  const options: PriorityOptions = {
    playable_lands: hand.filter(isLand).map((object) => object.id),
    // The commanders in the command zone and the Satchel's cards are cast like the hand's spells.
    castable: [
      ...waitingCommanders(view),
      ...(view.players[viewer]?.satchel ?? []),
      ...spells.slice(0, -1).map((object) => object.id),
    ],
    mana_abilities,
    can_act: true,
    can_pass: true,
  }
  return { id: 1, decision: { player: viewer, kind: { Priority: options } } }
}

const untappedCreatures = (view: StateView, seat: PlayerId): ObjectView[] =>
  view.objects.filter(
    (object) =>
      object.zone === 'Battlefield' &&
      object.controller === seat &&
      object.types.includes('Creature') &&
      object.permanent?.tapped === false,
  )

/** Every seat but `seat` that is still in, in turn order after it. */
const othersAfter = (view: StateView, seat: PlayerId): PlayerId[] =>
  view.players
    .filter((player) => player.seat !== seat && player.lost === null)
    .map((player) => player.seat)
    .sort((a, b) => ((a - seat + 99) % 99) - ((b - seat + 99) % 99))

/** The seats of {@link othersAfter} that play against `seat`. */
const opponentsAfter = (view: StateView, seat: PlayerId): PlayerId[] => {
  const mates = teammates(view.house_rules?.teams, seat)
  return othersAfter(view, seat).filter((other) => !mates.includes(other))
}

/**
 * The viewer declares attackers: every untapped creature that is not summoning sick may attack any opponent, or the
 * planeswalker `attackTable` put in play.
 */
const attack: DevPrompt = ({ view }) => {
  const viewer = view.viewer
  const friends = [viewer, ...teammates(view.house_rules?.teams, viewer)]
  const defenders: AttackTarget[] = [
    ...opponentsAfter(view, viewer).map((seat): AttackTarget => ({ Player: seat })),
    ...view.objects
      .filter(
        (object) =>
          (object.types.includes('Planeswalker') || object.types.includes('Battle')) &&
          !friends.includes(object.controller),
      )
      .map((object): AttackTarget => ({ Planeswalker: object.id })),
  ]
  const options: AttackOptions = {
    attackers: untappedCreatures(view, viewer)
      .filter((object) => object.permanent?.summoning_sick === false)
      .map((object) => ({ object: object.id, defenders })),
  }
  return { id: 1, decision: { player: viewer, kind: { DeclareAttackers: options } } }
}

/** The viewer declares blockers: every untapped creature may block each attacker that is aimed at the viewer. */
const block: DevPrompt = ({ view }) => {
  const viewer = view.viewer
  const can_block = view.combat.attackers
    .filter((attacker) => 'Player' in attacker.target && attacker.target.Player === viewer)
    .map((attacker) => attacker.object)
  const options: BlockOptions = {
    blockers: untappedCreatures(view, viewer).map((object) => ({ object: object.id, can_block })),
  }
  return { id: 1, decision: { player: viewer, kind: { DeclareBlockers: options } } }
}

/** Camouflage: the viewer divides its untapped creatures into one pile per attacker aimed at it. */
const piles: DevPrompt = ({ view }) => {
  const viewer = view.viewer
  const attackers = view.combat.attackers
    .filter((attacker) => 'Player' in attacker.target && attacker.target.Player === viewer)
    .map((attacker) => attacker.object)
  const creatures = untappedCreatures(view, viewer).map((object, at) => ({
    object: object.id,
    piles: at === 0 ? 2 : 1,
  }))
  const text = `Divide your creatures into ${attackers.length} piles. Each pile goes to an attacker at random, and each creature in it that can block that attacker does.`
  return { id: 1, decision: { player: viewer, kind: { R509BlockPiles: { attackers, creatures, text } } } }
}

/** Space Beleren: the viewer assigns its untapped creatures, in no sector yet, to sectors. */
const sectors: DevPrompt = ({ view }) => {
  const viewer = view.viewer
  const creatures = untappedCreatures(view, viewer).map((object) => object.id)
  const text = 'Assign each of your creatures to the alpha, beta or gamma sector.'
  return { id: 1, decision: { player: viewer, kind: { P170aAssignSectors: { creatures, text } } } }
}

/** Monitor Monitor: the viewer may pay {1} to reroll dice of a roll of three six-sided dice. */
const reroll: DevPrompt = ({ view }) => ({
  id: 1,
  decision: {
    player: view.viewer,
    kind: {
      R706ChooseDice: {
        roller: view.viewer,
        sides: 6,
        results: [2, 5, 1],
        min: 0,
        max: 3,
        purpose: { Reroll: '{1}' },
        text: 'Pay {1} to reroll any of these dice?',
      },
    },
  },
})

/** Bamboozling Beeble: the viewer chooses which of an opponent's two rolls is ignored. */
const ignoreRoll: DevPrompt = ({ view }) => ({
  id: 1,
  decision: {
    player: view.viewer,
    kind: {
      R706ChooseDice: {
        roller: (view.viewer + 1) % view.players.length,
        sides: 6,
        results: [6, 3],
        min: 1,
        max: 1,
        purpose: 'Ignore',
        text: 'Choose one of the rolls to ignore.',
      },
    },
  },
})

/** The attack with banding on the first creature that may attack, so a band can be formed (CR 702.22c). */
const attackBanding: DevPrompt = (context) => {
  const made = attack(context)
  const kind = made.decision.kind
  if ('DeclareAttackers' in kind) {
    const [first] = kind.DeclareAttackers.attackers
    if (first !== undefined) first.banding = true
  }
  return made
}

/** The attack with the first creature that may attack required to (goaded). */
const attackRequired: DevPrompt = (context) => {
  const made = attack(context)
  const kind = made.decision.kind
  if ('DeclareAttackers' in kind) {
    const [first] = kind.DeclareAttackers.attackers
    if (first !== undefined) kind.DeclareAttackers.required = [first.object]
  }
  return made
}

/** The block with the first two creatures required to block (the first can block one attacker only). */
const blockRequired: DevPrompt = (context) => {
  const made = block(context)
  const kind = made.decision.kind
  if ('DeclareBlockers' in kind) {
    const options = kind.DeclareBlockers
    const [first, second] = options.blockers
    const [only] = first?.can_block ?? []
    if (first !== undefined && only !== undefined) first.can_block = [only]
    options.required = [first, second].flatMap((blocker) => (blocker === undefined ? [] : [blocker.object]))
  }
  return made
}

/** A table for the moment a decision belongs to; the default fixture is in the middle of an attack. */
export type DevTable = (fixture: Fixture) => Fixture

const withView = (fixture: Fixture, change: Partial<StateView>): Fixture => ({
  ...fixture,
  view: { ...fixture.view, ...change },
})

/** The same objects with `ids` tapped, as attacking taps. */
const tapped = (objects: readonly ObjectView[], ids: ReadonlySet<ObjectId>): ObjectView[] =>
  objects.map((object) =>
    ids.has(object.id) && object.permanent !== null
      ? { ...object, permanent: { ...object.permanent, tapped: true } }
      : object,
  )

/** The turn is the viewer's and nobody has attacked yet; one of the first opponent's permanents is a planeswalker. */
const attackTable =
  (battle: boolean): DevTable =>
  (fixture) => {
    const { view } = fixture
    const owner = othersAfter(view, view.viewer)[0] ?? view.viewer
    const walker: ObjectView = battle
      ? {
          id: Math.max(...view.objects.map((object) => object.id)) + 1,
          owner,
          controller: owner,
          zone: 'Battlefield',
          name: 'Invasion of Theros',
          mana_cost: [{ Generic: 3 }, { Colored: 'Blue' }],
          supertypes: [],
          types: ['Battle'],
          subtypes: ['Siege'],
          colors: ['Blue'],
          power: null,
          toughness: null,
          abilities: [],
          permanent: { tapped: false, damage: 0, summoning_sick: false },
          protector: othersAfter(view, owner)[0] ?? owner,
        }
      : {
          id: Math.max(...view.objects.map((object) => object.id)) + 1,
          owner,
          controller: owner,
          zone: 'Battlefield',
          name: 'Jace, the Mind Sculptor',
          mana_cost: [{ Generic: 2 }, { Colored: 'Blue' }, { Colored: 'Blue' }],
          supertypes: ['Legendary'],
          types: ['Planeswalker'],
          subtypes: [],
          colors: ['Blue'],
          power: null,
          toughness: null,
          abilities: [],
          permanent: { tapped: false, damage: 0, summoning_sick: false },
        }
    const cards = [...(view.battlefield.cards ?? []), walker.id]
    return withView(fixture, {
      objects: [...view.objects, walker],
      battlefield: { count: cards.length, cards },
      turn: { ...view.turn, active: view.viewer, step: 'DeclareAttackers' },
      priority: null,
      combat: { attackers: [], attackers_declared: false, blockers_declared: [] },
    })
  }

/**
 * The active seat has attacked with six creatures and nobody has blocked: four at the viewer and, when there is a
 * third seat, two at another player (which the viewer may not block).
 */
const blockAttack: DevTable = (fixture) => {
  const { view } = fixture
  const active = view.turn.active
  const elsewhere = othersAfter(view, view.viewer).find((seat) => seat !== active)
  const declared = new Set(view.combat.attackers.map((attacker) => attacker.object))
  const more = untappedCreatures(view, active)
    .filter((object) => object.permanent?.summoning_sick === false && !declared.has(object.id))
    .map((object) => object.id)
  const ids = [...declared, ...more].slice(0, 6)
  const attackers = ids.map((object, index) => ({
    object,
    target: { Player: index < 4 || elsewhere === undefined ? view.viewer : elsewhere },
    blocked: false,
    blockers: [],
  }))
  return withView(fixture, {
    objects: tapped(view.objects, new Set(ids)),
    combat: { attackers, attackers_declared: true, blockers_declared: [] },
    priority: null,
  })
}

/**
 * That attack as the viewer meets it, with the forecast the engine would send now: the viewer has not blocked, so
 * their attackers are unblocked and lethal; another player (with a third seat) has double-blocked one of theirs.
 */
const blockTable: DevTable = (fixture) => withBlockForecast(blockAttack(fixture))

/** The Selesnya Evangel the viewer pays for: the copy in their hand, else any they own. */
const evangel = (view: StateView): ObjectView | undefined => {
  const hand = view.players[view.viewer]?.hand.cards ?? []
  const own = view.objects.filter(
    (object) => object.name === 'Selesnya Evangel' && object.owner === view.viewer,
  )
  return own.find((object) => hand.includes(object.id)) ?? own[0]
}

/**
 * Paying for Selesnya Evangel ({2}{W}{G}) from the hand, with the viewer's floating mana (two red, a green, a
 * colourless), every untapped land and mana rock, and one invented second ability (red) on the first rock so the
 * choice between abilities can be seen. The other pay prompts show hybrid and Phyrexian symbols.
 */
const pay: DevPrompt = ({ view }) => {
  const viewer = view.viewer
  const spell = evangel(view)
  const sources = view.objects.filter(
    (object) =>
      object.zone === 'Battlefield' &&
      object.controller === viewer &&
      object.permanent?.tapped === false &&
      object.abilities.length > 0,
  )
  const rock = sources.find((object) => !object.types.includes('Land'))
  const options: PayOptions = {
    spell: spell?.id ?? 0,
    cost: spell?.mana_cost ?? [{ Generic: 2 }, { Colored: 'White' }, { Colored: 'Green' }],
    pool: view.players[viewer]?.mana ?? { counts: [0, 0, 0, 0, 0, 0] },
    sources: sources.flatMap((object): ManaOption[] =>
      object.abilities.flatMap((ability, index): ManaOption[] =>
        'Mana' in ability
          ? [{ source: { object: object.id, ability: index }, produces: ability.Mana.produces }]
          : [],
      ),
    ),
    auto_available: true,
    can_cancel: true,
    life: view.players[viewer]?.life ?? 20,
    max_life: 0,
  }
  if (rock !== undefined) {
    options.sources.push({ source: { object: rock.id, ability: rock.abilities.length }, produces: 'Red' })
  }
  return { id: 1, decision: { player: viewer, kind: { PayMana: withProposal(options) } } }
}

/** A cost the viewer cannot pay (two blue, with three sources and none of them blue): no automatic payment. */
const payShort: DevPrompt = (fixture) => {
  const { id, decision } = pay(fixture)
  if (!('PayMana' in decision.kind)) return { id, decision }
  const { PayMana: options } = decision.kind
  const short: PayOptions = {
    ...options,
    cost: [{ Generic: 3 }, { Colored: 'Blue' }, { Colored: 'Blue' }],
    pool: { counts: [0, 0, 0, 0, 0, 0] },
    sources: options.sources.filter((option) => option.produces !== 'Blue').slice(0, 3),
    auto_available: false,
  }
  return { id, decision: { ...decision, kind: { PayMana: withProposal(short) } } }
}

const HYBRID_COST: ManaCost = [
  { Generic: 1 },
  { Hybrid: ['Green', 'White'] },
  { MonoHybrid: 'Blue' },
  { Phyrexian: 'White' },
  { HybridPhyrexian: ['Green', 'Blue'] },
]

/**
 * Hybrid, monocolored hybrid and Phyrexian symbols in one cost, `{1}{G/W}{2/U}{W/P}{G/U/P}`, with 20 life: two
 * symbols that life can pay, each with a switch, and the lands to pay the rest from.
 */
const payHybrid: DevPrompt = (fixture) => {
  const { id, decision } = pay(fixture)
  if (!('PayMana' in decision.kind)) return { id, decision }
  const { PayMana: options } = decision.kind
  const mixed: PayOptions = { ...options, cost: HYBRID_COST, life: 20, max_life: 4 }
  return { id, decision: { ...decision, kind: { PayMana: withProposal(mixed) } } }
}

/**
 * The opening hands: the stage is the mulligan, the viewer is at `viewerStatus` after one mulligan and the other seats
 * are spread over the steps of the procedure, so the line that lists every seat has something to say.
 */
const openingTable =
  (viewerStatus: MulliganStatus): DevTable =>
  (fixture) => {
    const steps: [MulliganStatus, number][] = [
      ['Kept', 0],
      ['Mulliganing', 1],
      ['Deciding', 2],
      [{ Bottoming: 2 }, 2],
    ]
    const players = fixture.view.players.map((player) => {
      if (player.seat === fixture.view.viewer) return { ...player, mulligan: viewerStatus, mulligans: 1 }
      const [mulligan, mulligans] = steps[(player.seat + steps.length - 1) % steps.length] ?? steps[0] ?? []
      return mulligan === undefined ? player : { ...player, mulligan, mulligans: mulligans ?? 0 }
    })
    return withView(fixture, { stage: 'Mulligan', players })
  }

/**
 * The opening hands with the viewer's teammate (seat 2 with `?teams=2hg`) deciding too, its hand in sight, so the
 * viewer may advise on it (CR 805.3a).
 */
const consultTable: DevTable = (fixture) => {
  const opening = openingTable('Deciding')(fixture)
  const own = opening.view.players.find((player) => player.seat === opening.view.viewer)?.hand.cards ?? []
  const players = opening.view.players.map((player) =>
    player.seat === 2
      ? { ...player, mulligan: 'Deciding' as const, mulligans: 0, hand: { ...player.hand, cards: [...own] } }
      : player,
  )
  return withView(opening, { players })
}

/** The spell being paid for gets the hybrid cost too, so its card in the hand draws the symbols. */
const hybridTable: DevTable = (fixture) => {
  const { objects } = fixture.view
  const spell = evangel(fixture.view)
  return withView(fixture, {
    objects: objects.map((object) =>
      object.id === spell?.id ? { ...object, mana_cost: HYBRID_COST } : object,
    ),
  })
}

/** The plain payment with a mana ability that does more than add mana (a roll), offered as a button and a card. */
const payAnnounced: DevPrompt = (fixture) => {
  const { id, decision } = pay(fixture)
  if (!('PayMana' in decision.kind)) return { id, decision }
  const options = decision.kind.PayMana
  const { view } = fixture
  const box = view.objects.find(
    (object) =>
      object.zone === 'Battlefield' &&
      object.controller === view.viewer &&
      !object.types.includes('Land') &&
      !options.sources.some((option) => option.source.object === object.id),
  )
  const announced = box === undefined ? [] : [{ object: box.id, ability: 0 }]
  return { id, decision: { ...decision, kind: { PayMana: { ...options, announced } } } }
}

/** The same cost when the viewer has 3 life: 2 can be paid for one symbol, not for both, and the switch for the second is dead. */
const payLowLife: DevPrompt = (fixture) => {
  const { id, decision } = payHybrid(fixture)
  if (!('PayMana' in decision.kind)) return { id, decision }
  const low: PayOptions = { ...decision.kind.PayMana, life: 3, max_life: 2 }
  return { id, decision: { ...decision, kind: { PayMana: withProposal(low) } } }
}

/** One generic mana with no mana floating and Doom Blade in hand: the swamp pays it too, and then no black is left for the Blade. */
const payStakes: DevPrompt = (fixture) => {
  const { id, decision } = pay(fixture)
  if (!('PayMana' in decision.kind)) return { id, decision }
  const options: PayOptions = {
    ...decision.kind.PayMana,
    cost: [{ Generic: 1 }],
    pool: { counts: [0, 0, 0, 0, 0, 0] },
  }
  const { view } = fixture
  const hand = view.players[view.viewer]?.hand.cards ?? []
  const blade = view.objects.find((object) => hand.includes(object.id) && object.name === 'Doom Blade')
  const at_stake = blade === undefined ? [] : [{ object: blade.id, costs: [blade.mana_cost ?? []] }]
  return {
    id,
    decision: { ...decision, kind: { PayMana: withProposal(options) } },
    asking: { source: options.spell, at_stake },
  }
}

/** The same payment when the cast may not be backed out of: no Undo button, and the sentence does not mention it. */
const payLocked: DevPrompt = (fixture) => {
  const { id, decision } = pay(fixture)
  if (!('PayMana' in decision.kind)) return { id, decision }
  const locked: PayOptions = { ...decision.kind.PayMana, can_cancel: false }
  return { id, decision: { ...decision, kind: { PayMana: locked } } }
}

/** A decision about the viewer's hand, such as an opening hand to judge or cards to discard. */
const aboutHand =
  (kind: (hand: ObjectId[]) => DecisionKind): DevPrompt =>
  ({ view }) => ({
    id: 1,
    decision: { player: view.viewer, kind: kind(view.players[view.viewer]?.hand.cards ?? []) },
  })

/** The prompts by their `?prompt=` name. */
export const DEV_PROMPTS: Record<string, DevPrompt> = {
  priority,
  // The same decisions on a response clock (`devGame` starts the countdown; nothing ticks it in the dev route).
  'priority-clock': (fixture) => ({ ...priority(fixture), deadlineMs: 10_000 }),
  piles,
  sectors,
  reroll,
  'ignore-roll': ignoreRoll,
  // The viewer holds priority in a declare-blockers step whose blocks are made: the forecast is all there is to read.
  forecast: priority,
  'forecast-choice': priority,
  'forecast-walker': priority,
  // The controls of the Priority prompt at other moments (`DEV_TABLES`): the viewer's turn, its last window, a quiet one.
  'priority-main': priority,
  'priority-end': priority,
  'priority-wait': priority,
  // The viewer's own spell with clauses left to the table has resolved: the prompt says to apply them (`devGame` sets `byHand`).
  'priority-byhand': priority,
  // The same with abilities to activate on two creatures, a graveyard card and the commander (`dev/abilityScene.ts`).
  'priority-abilities': withAbilities(priority),
  // The same with Rooms of the viewer's whose locked doors it may unlock (`dev/roomsScene.ts`).
  'priority-rooms': withRooms(priority),
  // A hand card that can be cast or typecycled (`dev/cyclingScene.ts`): the chooser names both with their costs.
  'priority-cycling': withCycling(priority),
  'priority-cycling-only': withCyclingOnly(priority),
  'priority-stack-ability': priority,
  'priority-forecast': priority,
  'priority-companion': priority,
  // The same at a Delves boss fight: the last seat a boss in its second phase, another seat a fallen hero's Spirit.
  'priority-delve': priority,
  // The same with a creature on top of the viewer's library that it sees and may cast (`dev/topCardScene.ts`).
  'priority-top': withTopCast(priority),
  // Three hand spells left out with the server's reasons: One Voice, sorcery speed, too little mana (`dev/blockedScene.ts`).
  'priority-blocked': withBlocked(priority),
  // An Aura with nothing to enchant, an unearth card short of mana and an X ability with no target (`dev/detailScene.ts`).
  'priority-detail': withDetail(priority),
  attack,
  'attack-battle': attack,
  block,
  'block-required': blockRequired,
  'attack-required': attackRequired,
  'attack-banding': attackBanding,
  'block-clock': (fixture) => ({ ...block(fixture), deadlineMs: 45_000 }),
  mulligan: aboutHand((hand) => ({
    Mulligan: {
      hand,
      mulligans_taken: 1,
      can_mulligan: true,
      free_mulligans: 0,
      bottom_if_keep: 1,
      bottom_if_mulligan: 2,
    },
  })),
  // A table of more than two players, with one free mulligan (CR 103.5c): the next mulligan costs no card.
  'mulligan-free': aboutHand((hand) => ({
    Mulligan: {
      hand,
      mulligans_taken: 0,
      can_mulligan: true,
      free_mulligans: 1,
      bottom_if_keep: 0,
      bottom_if_mulligan: 0,
    },
  })),
  bottom: aboutHand((hand) => ({ BottomCards: { hand, count: 2 } })),
  // The keep beside a teammate still deciding (`?teams=2hg`), whom the viewer may advise.
  consult: aboutHand((hand) => ({
    Mulligan: {
      hand,
      mulligans_taken: 0,
      can_mulligan: true,
      free_mulligans: 1,
      bottom_if_keep: 0,
      bottom_if_mulligan: 0,
    },
  })),
  discard: aboutHand((hand) => ({ Discard: { hand: hand.slice(0, -1), count: 2 } })),
  damage: assignDamage(2),
  damage3: assignDamage(3),
  damage1: assignDamage(1),
  'damage-banding': assignBandedDamage,
  pay,
  'pay-short': payShort,
  'pay-locked': payLocked,
  'pay-stakes': payStakes,
  'pay-hybrid': payHybrid,
  'pay-low-life': payLowLife,
  'pay-announced': payAnnounced,
  'pay-sources': paySources,
  'pay-marks': payMarks,
  'pay-creature-land': payCreatureLand,
  'pay-lotus': payLotus,
  'pay-lotus-six': payLotusSix,
  'pay-crowd': payCrowd,
  'pay-crowd-120': payCrowdHuge,
  'pay-cycling': payCycling,
  'commander-return': commanderReturn,
  ...ASK_PROMPTS,
  ...ASKED_PROMPTS,
  ...LOOP_PROMPTS,
  ...TWIN_PROMPTS,
  ...REMOVE_PROMPTS,
  ...TOGETHER_PROMPTS,
  ...EFFECT_PROMPTS,
  ...LOOKED_PROMPTS,
  ...ANNOUNCE_PROMPTS,
}

/**
 * A quiet moment of `step` with nothing on the stack, on the viewer's turn or on the next seat's. The viewer holds
 * priority, which is what the controls of the Priority prompt read ("Next: Combat", "End turn", "Continue"), or the
 * active seat does while the viewer is passing for the whole turn.
 */
const quietMoment =
  (step: Step, own: boolean, viewerHolds = true): DevTable =>
  (fixture) => {
    const { view } = fixture
    const active = own ? view.viewer : (othersAfter(view, view.viewer)[0] ?? view.viewer)
    return withView(fixture, {
      turn: { ...view.turn, active, step },
      stack: { count: 0, cards: [] },
      combat: { attackers: [], attackers_declared: false, blockers_declared: [] },
      combat_forecast: null,
      priority: { holder: viewerHolds ? view.viewer : active, passed: [] },
    })
  }

/** Prompts that need another moment of the game than the default fixture shows, by `?prompt=` name. */
export const DEV_TABLES: Record<string, DevTable> = {
  attack: attackTable(false),
  'attack-battle': attackTable(true),
  block: blockTable,
  'block-required': blockTable,
  'attack-required': attackTable(false),
  'attack-banding': attackTable(false),
  'block-clock': blockTable,
  forecast: forecastScene,
  'attack-sides': sidesAttackScene,
  'forecast-choice': forecastChoiceScene,
  'forecast-walker': walkerScene,
  'pay-hybrid': hybridTable,
  'pay-low-life': hybridTable,
  'pay-sources': paySourcesTable,
  'pay-marks': payMarksTable,
  'pay-creature-land': payCreatureLandTable,
  'pay-lotus': payLotusTable,
  'pay-lotus-six': payLotusTable,
  'pay-crowd': payCrowdTable,
  'pay-crowd-120': payCrowdHugeTable,
  mulligan: openingTable('Deciding'),
  'mulligan-free': openingTable('Deciding'),
  bottom: openingTable({ Bottoming: 2 }),
  consult: consultTable,
  // Priority over the fixture's own stack is `priority`: the opponent's turn, three spells, "Resolve <the top one>".
  'priority-main': quietMoment('Main1', true),
  'priority-end': quietMoment('End', true),
  'priority-wait': quietMoment('Upkeep', false),
  'priority-byhand': quietMoment('Main1', true),
  'priority-abilities': abilitiesTable,
  'priority-rooms': roomsTable,
  'priority-cycling': (fixture) => cyclingTable(quietMoment('Main1', true)(fixture)),
  'priority-cycling-only': (fixture) => cyclingTable(quietMoment('Main1', true)(fixture)),
  'pay-cycling': (fixture) => cyclingTable(quietMoment('Main1', true)(fixture)),
  'priority-stack-ability': stackAbilityTable,
  'priority-forecast': forecastStackTable,
  'priority-companion': companionTable,
  'priority-delve': (fixture) => {
    const { view } = fixture
    const last = view.players.length - 1
    const players = view.players.map((player, at) =>
      at === last
        ? { ...player, boss: { phases: ['The Nest Stirs', 'Swarm Queen'], begun: 1 } }
        : at === 1 && last > 1
          ? { ...player, life: 0, spirit: true }
          : player,
    )
    return { ...fixture, view: { ...view, players } }
  },
  'priority-top': (fixture) => withTopCard(quietMoment('Main1', true)(fixture)),
  'priority-blocked': quietMoment('Upkeep', false),
  'priority-detail': (fixture) => withDetailCards(quietMoment('Main1', true)(fixture)),
  yield: quietMoment('Upkeep', false, false),
  // Passing until the stack is empty is asked over a stack: the fixture's three spells, the active seat holding priority.
  'yield-resolve': (fixture) =>
    withView(fixture, { priority: { holder: fixture.view.turn.active, passed: [] } }),
  'yield-turn': quietMoment('Upkeep', false, false),
  'pass-turn': quietMoment('Upkeep', false, false),
  'commander-return': commanderReturnTable,
  ...ASK_TABLES,
  ...ASKED_TABLES,
  ...TWIN_TABLES,
  ...REMOVE_TABLES,
  ...EFFECT_MOMENTS,
  ...LOOKED_MOMENTS,
  'look-top': lookTopMoment,
}

/**
 * The yields the dev table can start in, by `?prompt=` name: the seat is already passing, so no decision is pending and
 * the line that says so is drawn with its "Stop passing" button.
 */
export const DEV_YIELDS: Record<string, YieldUntil> = {
  yield: 'EndOfTurn',
  'yield-resolve': 'Resolve',
  'yield-turn': 'MyTurn',
  'pass-turn': 'MyTurnThrough',
}
