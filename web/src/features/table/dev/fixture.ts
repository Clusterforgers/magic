/**
 * A realistic table for the dev route and the tests: every seat has about 40 permanents (lands, creatures, artifacts
 * and enchantments, some tapped, summoning sick or damaged), a graveyard and a commander; the viewer has a hand; an
 * attack is under way with blockers; three spells are on the stack and there are about 50 log events.
 */
import type { LogEntry } from '@/play/store'
import type { ChatLine } from '@/play/talk'
import type {
  CombatView,
  ManaPool,
  ObjectId,
  ObjectView,
  PlayerId,
  PlayerView,
  StateView,
  TokenOfferView,
  Zone,
  ZoneView,
} from '@/protocol/generated'
import { COMMANDERS, CREATURES, INSTANTS, LANDS, OTHERS, PARTNERS, PLANESWALKER } from './cards'
import type { NonEmpty, Template } from './cards'
import { buildLog } from './fixtureLog'
import { withManaNow } from './devManaNow'

/** The tokens the viewer's cards make, for the Tokens row of the Commands panel. */
const DEV_TOKENS: TokenOfferView[] = [
  {
    card: 'Abstruse Interference',
    index: 0,
    name: 'Eldrazi Scion',
    types: ['Creature'],
    subtypes: ['Eldrazi', 'Scion'],
    power: 1,
    toughness: 1,
    rules: ['Sacrifice this token: Add {C}.'],
  },
  {
    card: 'Angelic Sleuth',
    index: 0,
    name: 'Clue',
    types: ['Artifact'],
    subtypes: ['Clue'],
    rules: ['{2}, Sacrifice this token: Draw a card.'],
  },
]

/** The text the dev page prints, so a production bundle can be searched for any trace of the fixture. */
export const FIXTURE_MARKER = 'dev-table-fixture-8e1c'

/** The names the fixture gives its seats, in seat order. */
export const NAMES = ['Alice', 'Bo', 'Cy', 'Dee', 'Eli', 'Fay', 'Gus', 'Hana', 'Ivo', 'Jun', 'Kit', 'Lena']

/** The name of seat `seat`: the list first, then the same names numbered again for as many seats as there are. */
export function nameOf(seat: number): string {
  const name = NAMES[seat % NAMES.length] ?? `Seat ${seat + 1}`
  return seat < NAMES.length ? name : `${name} ${Math.floor(seat / NAMES.length) + 1}`
}

/** What to build. */
export interface FixtureOptions {
  /** 2 to 12. */
  seats: number
  /** The seat that looks at the table; 0 by default. */
  viewer?: PlayerId
  /** Permanents per seat; 40 by default. */
  permanents?: number
  /** The seat whose turn it is and who attacks; the seat after the viewer by default. */
  active?: PlayerId
  /** Cards in the viewer's hand, 0 to 24; 7 by default. */
  hand?: number
  /** Cards in the viewer's Delves Satchel, 0 to 24; none by default. */
  satchel?: number
  /**
   * `duel`: an early Commander board of 12 permanents for the viewer (a planeswalker and a commander among them) and
   * 10 for every other seat; `heavy` (the default): 40 a seat.
   */
  board?: 'duel' | 'heavy'
}

/** The permanents of the duel board: the viewer's (its commander joins them) and every other seat's. */
const DUEL_OWN = 11
const DUEL_THEIRS = 10

/** The table, its log and chat, and the seat names. */
export interface Fixture {
  view: StateView
  log: LogEntry[]
  chat: ChatLine[]
  names: string[]
}

/** The ids of the cards one seat owns, by place. */
export interface SeatCards {
  lands: ObjectId[]
  creatures: ObjectId[]
  others: ObjectId[]
  graveyard: ObjectId[]
  hand: ObjectId[]
  command: ObjectId[]
}

/** What `buildLog` needs to name real cards. */
export interface LogContext {
  names: string[]
  viewer: PlayerId
  active: PlayerId
  defender: PlayerId
  cards: SeatCards[]
  attackers: ObjectId[]
  blockers: ObjectId[]
  stack: ObjectId[]
}

const zoneView = (cards: ObjectId[]): ZoneView => ({ count: cards.length, cards })
const hidden = (count: number): ZoneView => ({ count, cards: null })
const NO_MANA: ManaPool = { counts: [0, 0, 0, 0, 0, 0] }

/** How often a commander was cast from the command zone: seat 1 twice, seat 0's first partner and seat 3 once. */
function commanderCasts(seat: PlayerId, index: number): { casts: number; tax: number } {
  const casts = index > 0 ? 0 : seat === 1 ? 2 : seat === 0 || seat === 3 ? 1 : 0
  return { casts, tax: 2 * casts }
}

/**
 * The commander damage a seat has taken: seat 1's commander dealt 14 to seat 0 and 20 to seat 2, seat 0's first
 * partner 6 to seat 1; the other seats took none.
 */
function commanderDamage(
  seat: PlayerId,
  seats: number,
  cards: readonly SeatCards[],
  objects: readonly ObjectView[],
): Pick<PlayerView, 'commander_damage'> {
  const of = (owner: PlayerId): ObjectId | undefined => cards[owner]?.command[0]
  const hits: [PlayerId, PlayerId, number][] = [
    [1, 0, 14],
    [1, 2, 20],
    [0, 1, 6],
  ]
  const damage = hits.flatMap(([from, to, amount]) => {
    const commander = of(from)
    const name = objects.find((object) => object.id === commander)?.name ?? ''
    return to === seat && to < seats && commander !== undefined ? [{ commander, name, damage: amount }] : []
  })
  return damage.length === 0 ? {} : { commander_damage: damage }
}

/** Has `land` make one more mana of its kind by a Wild Growth. */
function doubled(land: ObjectView): void {
  land.activated = land.abilities.flatMap((ability) =>
    'Mana' in ability
      ? [
          {
            cost: '{T}',
            effect: 'Add mana.',
            mana: true,
            ways: [
              {
                mana: [ability.Mana.produces, ability.Mana.produces],
                by: [{ name: 'Wild Growth', more: 1 }],
              },
            ],
          },
        ]
      : [],
  )
}

/** Builds a table of `seats` seats; the same options always give the same table. */
export function buildFixture(options: FixtureOptions): Fixture {
  const seats = Math.max(2, Math.floor(options.seats))
  const viewer = options.viewer ?? 0
  const active = options.active ?? (viewer + 1) % seats
  const defender = active === viewer ? (viewer + 1) % seats : viewer
  const duel = options.board === 'duel'
  const countsOf = (seat: PlayerId): { landCount: number; creatureCount: number; otherCount: number } => {
    const perSeat = duel ? (seat === viewer ? DUEL_OWN : DUEL_THEIRS) : (options.permanents ?? 40)
    const landCount = Math.round(perSeat * 0.4)
    const creatureCount = Math.round(perSeat * 0.35)
    return { landCount, creatureCount, otherCount: Math.max(0, perSeat - landCount - creatureCount) }
  }

  const objects: ObjectView[] = []
  let nextId = 1
  const add = (template: Template, owner: PlayerId, zone: Zone, controller: PlayerId = owner): ObjectView => {
    const permanent = zone === 'Battlefield' ? { tapped: false, damage: 0, summoning_sick: false } : null
    const object: ObjectView = {
      id: nextId,
      owner,
      controller,
      zone,
      name: template.name,
      mana_cost: template.cost,
      supertypes: template.supertypes ?? [],
      types: template.types,
      subtypes: template.subtypes ?? [],
      colors: template.colors,
      power: template.power ?? null,
      toughness: template.toughness ?? null,
      abilities: template.produces === undefined ? [] : [{ Mana: { produces: template.produces } }],
      permanent,
    }
    nextId += 1
    objects.push(object)
    return object
  }
  const edit = (id: ObjectId, change: (object: ObjectView) => void): void => {
    const object = objects.find((candidate) => candidate.id === id)
    if (object !== undefined) change(object)
  }
  const pick = <T>(list: NonEmpty<T>, index: number): T => list[index % list.length] ?? list[0]

  const cards: SeatCards[] = []
  const satchelIds: ObjectId[] = []
  for (let seat = 0; seat < seats; seat += 1) {
    const mine: SeatCards = { lands: [], creatures: [], others: [], graveyard: [], hand: [], command: [] }
    const { landCount, creatureCount, otherCount } = countsOf(seat)
    for (let i = 0; i < landCount; i += 1) {
      const land = add(pick(LANDS, i + seat), seat, 'Battlefield')
      if (i % 3 === 0 && land.permanent !== null) land.permanent.tapped = true
      // A duel shows lands that make more than one mana, whose mark the others never wear.
      if (duel && i % 3 === 2) doubled(land)
      mine.lands.push(land.id)
    }
    for (let i = 0; i < creatureCount; i += 1) {
      const creature = add(pick(CREATURES, i + 2 * seat), seat, 'Battlefield')
      if (creature.permanent !== null) {
        if (i % 5 === 1) creature.permanent.tapped = true
        else if (i >= creatureCount - 2) creature.permanent.summoning_sick = true
        if (i % 6 === 3) creature.permanent.damage = 1
      }
      mine.creatures.push(creature.id)
    }
    for (let i = 0; i < otherCount; i += 1) {
      const other = add(duel && i === 0 ? PLANESWALKER : pick(OTHERS, i + seat), seat, 'Battlefield')
      if (i % 4 === 0 && other.permanent !== null && other.abilities.length > 0) other.permanent.tapped = true
      mine.others.push(other.id)
    }
    const yard: Template[] = [
      pick(CREATURES, seat),
      pick(INSTANTS, seat),
      pick(CREATURES, seat + 5),
      pick(INSTANTS, seat + 2),
      pick(LANDS, seat),
    ]
    for (const template of yard) mine.graveyard.push(add(template, seat, { Graveyard: seat }).id)
    // Seat 0 plays a partner pair; every other seat one commander.
    for (const template of seat === 0 ? PARTNERS : [pick(COMMANDERS, seat)]) {
      mine.command.push(add(template, seat, { Command: seat }).id)
    }
    // On the duel board the viewer's second partner is on the battlefield, in its creatures' lane.
    const fielded = duel && seat === viewer ? mine.command[1] : undefined
    if (fielded !== undefined) {
      edit(fielded, (object) => {
        object.zone = 'Battlefield'
        object.permanent = { tapped: false, damage: 0, summoning_sick: false }
      })
      mine.creatures.push(fielded)
    }
    // Two of the viewer's creatures run on drafts: one a player read, one nobody has read yet.
    if (seat === viewer) {
      const [first, second] = mine.creatures
      if (first !== undefined)
        edit(first, (object) => Object.assign(object, { read: true, unverified: true }))
      if (second !== undefined) edit(second, (object) => Object.assign(object, { read: true }))
    }
    if (seat === viewer) {
      const hand: Template[] = [
        pick(LANDS, 1),
        pick(LANDS, 3),
        pick(CREATURES, 4),
        pick(CREATURES, 9),
        pick(CREATURES, 12),
        pick(INSTANTS, 0),
        pick(INSTANTS, 4),
      ]
      const wanted = Math.min(24, Math.max(0, Math.floor(options.hand ?? hand.length)))
      for (let more = hand.length; more < wanted; more += 1) {
        hand.push(pick(more % 3 === 0 ? INSTANTS : more % 3 === 1 ? CREATURES : LANDS, more * 3 + 1))
      }
      hand.length = wanted
      for (const template of hand) mine.hand.push(add(template, seat, { Hand: seat }).id)
      const satchel = Math.min(24, Math.max(0, Math.floor(options.satchel ?? 0)))
      for (let at = 0; at < satchel; at += 1) {
        const template = pick(at % 2 === 0 ? INSTANTS : CREATURES, at * 5 + 2)
        satchelIds.push(add(template, seat, { Command: seat }).id)
      }
    }
    cards.push(mine)
  }

  // Combat: the active seat attacks with three untapped creatures; the defender double-blocks the first.
  const attackers = (cards[active]?.creatures ?? [])
    .filter((id) => objects.find((o) => o.id === id)?.permanent?.tapped === false)
    .slice(0, 3)
  const blockers = (cards[defender]?.creatures ?? []).slice(0, 2)
  for (const id of attackers) {
    edit(id, (object) => {
      if (object.permanent !== null) object.permanent.tapped = true
    })
  }
  const combat: CombatView = {
    attackers: attackers.map((object, index) => ({
      object,
      target: { Player: defender },
      blocked: index === 0,
      blockers: index === 0 ? blockers : [],
    })),
    attackers_declared: true,
    blockers_declared: [defender],
  }

  const stackSpells: [Template, PlayerId][] = [
    [pick(INSTANTS, 1), (viewer + 2) % seats],
    [pick(INSTANTS, 2), active],
    [pick(INSTANTS, 0), viewer],
  ]
  const stack = stackSpells.map(([template, caster]) => add(template, caster, 'Stack').id)
  // The duel board shows the opponent's corner with an exile of two.
  const exileOwners = duel
    ? [viewer, (viewer + 1) % seats, (viewer + 1) % seats]
    : [viewer, active, (viewer + 2) % seats]
  const exile = exileOwners.map((owner, index) => add(pick(INSTANTS, index + 3), owner, 'Exile').id)

  // The shared battlefield lists one seat's permanent after another's, as entering the game over time would.
  const lanes = cards.map((mine) => [...mine.lands, ...mine.creatures, ...mine.others])
  const battlefield: ObjectId[] = []
  for (let i = 0; i < Math.max(...lanes.map((lane) => lane.length)); i += 1) {
    for (const lane of lanes) {
      const id = lane[i]
      if (id !== undefined) battlefield.push(id)
    }
  }

  const players: PlayerView[] = cards.map((mine, seat) => ({
    seat,
    life: 40 - 2 * seat,
    lost: null,
    mana:
      seat === viewer
        ? { counts: [0, 0, 0, 2, 1, 1] }
        : seat === active
          ? { counts: [1, 0, 0, 0, 0, 0] }
          : NO_MANA,
    mulligans: 0,
    mulligan: 'Kept',
    hand: seat === viewer ? zoneView(mine.hand) : hidden(5 + (seat % 3)),
    ...(seat === viewer && satchelIds.length > 0 ? { satchel: satchelIds } : {}),
    library: hidden(48 - seat),
    graveyard: zoneView(mine.graveyard),
    command: zoneView(
      mine.command.filter((id) => objects.find((object) => object.id === id)?.zone !== 'Battlefield'),
    ),
    commanders: mine.command.map((object, index) => ({ object, ...commanderCasts(seat, index) })),
    commander_lethal: 21,
    // One opponent plays with an Attraction deck and a Contraption deck, so the table shows their chips.
    ...(seat === 1 ? { attraction_deck: 9, contraption_deck: 7, sprocket_marker: 2 } : {}),
    ...commanderDamage(seat, seats, cards, objects),
    bank: 0,
    // A chess-clock tally per seat, past an hour at many seats; standing still, so the table starts no timer.
    turn_time_ms: 125_000 + seat * 437_000,
    connected: true,
  }))

  const view: StateView = {
    objects: [...objects].sort((a, b) => a.id - b.id),
    viewer,
    format: 'Commander',
    stage: 'Turns',
    first_player: 0,
    turn: { number: 5, round: Math.ceil(5 / seats), active, step: 'DeclareBlockers', lands_played: 1 },
    priority: { holder: viewer, passed: [active] },
    players: withManaNow(players, objects),
    battlefield: zoneView(battlefield),
    stack: zoneView(stack),
    exile: zoneView(exile),
    combat,
    combat_forecast: null,
    tokens: DEV_TOKENS,
    result: null,
  }
  const names = Array.from({ length: seats }, (_, seat) => nameOf(seat))
  const log = buildLog({ names, viewer, active, defender, cards, attackers, blockers, stack })
  const chat: ChatLine[] = [
    { from: active, text: 'Attacking with the whole squad.' },
    { from: viewer, text: 'I have a response.' },
    // With two seats the third voice is the attacker again, never the viewer twice in a row.
    {
      from: seats > 2 ? (viewer + 2) % seats : active,
      text: 'Counterspell on the bolt, if it comes to that.',
    },
  ]
  return { view, log, chat, names }
}
