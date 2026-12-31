/**
 * The dev table's `?pod=<case>`: everything the pod of a player may have to say, one case at a time or several joined
 * by a dot (`?pod=name.poison`), on the viewer and on every opponent alike. `quiet` clears what the fixture itself puts
 * on the pods and `worst` is the worst mix of all. docs/ui-seat.md lists the cases.
 */
import type {
  ActivatedView,
  CounterKind,
  ObjectId,
  ObjectView,
  PlayerEffect,
  PlayerId,
  PlayerView,
  StateView,
} from '@/protocol/generated'
import { withManaNow } from './devManaNow'
import type { Fixture } from './fixture'

/** What a case may change: the players and the table in place, the objects through `put`. */
interface Scene {
  view: StateView
  names: string[]
  /** Adds an object of `owner` and answers its id. */
  put: (owner: PlayerId, over: Partial<ObjectView>) => ObjectId
}

/** The first id of the objects the scene adds, above every id of the fixture. */
const FIRST_ID = 900_000

type Case = (scene: Scene, player: PlayerView, place: number) => void

const other = (name: string): CounterKind => ({ Other: name })

const yard = (
  { view, put }: Scene,
  player: PlayerView,
  cards: readonly Partial<ObjectView>[],
  keep = false,
): void => {
  const zone = { Graveyard: player.seat }
  const ids = cards.map((card) => put(player.seat, { zone, types: ['Sorcery'], ...card }))
  const old = player.graveyard.cards ?? []
  if (!keep) view.objects = view.objects.filter((object) => !old.includes(object.id))
  const all = keep ? [...ids, ...old] : ids
  player.graveyard = { count: all.length, cards: all }
}

const exile = (
  { view, put }: Scene,
  player: PlayerView,
  cards: readonly Partial<ObjectView>[],
): ObjectId[] => {
  const ids = cards.map((card) => put(player.seat, { zone: 'Exile', types: ['Instant'], ...card }))
  const all = [...(view.exile.cards ?? []), ...ids]
  view.exile = { count: all.length, cards: all }
  return ids
}

/** A permanent of `player` that only stands for what it brings: it is on the table but in no lane's way. */
const permanent = ({ view, put }: Scene, player: PlayerView, over: Partial<ObjectView>): ObjectId => {
  const id = put(player.seat, {
    zone: 'Battlefield',
    types: ['Enchantment'],
    permanent: { tapped: false, damage: 0, summoning_sick: false },
    ...over,
  })
  const all = [...(view.battlefield.cards ?? []), id]
  view.battlefield = { count: all.length, cards: all }
  return id
}

const ability = (cost: string, effect: string, keyword?: string): ActivatedView => ({
  cost,
  effect,
  ...(keyword === undefined ? {} : { keyword }),
})

const effects = (player: PlayerView, ...list: [PlayerEffect, string][]): void => {
  player.effects = [...(player.effects ?? []), ...list.map(([effect]) => effect)]
  player.sources = [...(player.sources ?? []), ...list.map(([effect, source]) => ({ effect, source }))]
}

const counters = (player: PlayerView, ...list: [CounterKind, number][]): void => {
  player.counters = [...(player.counters ?? []), ...list]
}

const LOOTING = {
  name: 'Faithless Looting',
  colors: ['Red'],
  keywords: ['Flashback'],
} satisfies Partial<ObjectView>
const SKELETON = {
  name: 'Reassembling Skeleton',
  types: ['Creature'],
  colors: ['Black'],
  power: 1,
  toughness: 1,
  activated: [ability('{1}{B}', 'Return this card from your graveyard to the battlefield tapped.')],
} satisfies Partial<ObjectView>
const PLAIN = {
  name: 'Goblin Piledriver',
  types: ['Creature'],
  colors: ['Red'],
  power: 1,
  toughness: 2,
} satisfies Partial<ObjectView>
const COMMAND = {
  name: "Kolaghan's Command",
  types: ['Instant'],
  colors: ['Black', 'Red'],
} satisfies Partial<ObjectView>
const LAND = { name: 'Wooded Foothills', types: ['Land'], colors: [] } satisfies Partial<ObjectView>
const LONG = {
  name: 'Okina, Temple to the Grandfathers',
  types: ['Land'],
  colors: [],
} satisfies Partial<ObjectView>

const LONG_NAMES = [
  'Bartholomew Longfellow the Third',
  'WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW',
  '🧙🏽‍♀️ Zoë 🐉🔥',
  'Bartholomew Longfellow the First',
]

/** The cases by the name `?pod=` takes. */
export const POD_CASES: Readonly<Record<string, Case>> = {
  name: ({ names }, player, place) => {
    names[player.seat] = LONG_NAMES[place % LONG_NAMES.length] ?? ''
  },
  life3: (_, player) => {
    player.life = 137
  },
  negative: (_, player) => {
    player.life = -12
  },
  thousands: (_, player) => {
    player.life = 1_000_042
  },
  low: (_, player) => {
    player.life = 3
  },
  piles: (_, player) => {
    player.library = { count: 214, cards: null }
    if (player.hand.cards === null) player.hand = { count: 23, cards: null }
  },
  // The last cards of a library: a draw from an empty one loses.
  lastcards: (_, player) => {
    player.library = { count: 2, cards: null }
  },
  mana: (_, player) => {
    player.mana = { counts: [2, 1, 3, 12, 1, 4] }
  },
  poison: (_, player) => counters(player, ['poison', 9]),
  counters: (_, player) =>
    counters(
      player,
      ['poison', 4],
      [other('energy'), 128],
      [other('experience'), 3],
      [other('rad'), 7],
      [other('ticket'), 2],
      [other('acorn'), 1],
    ),
  damage: ({ view }, player) => {
    player.commander_damage = [
      ['Atraxa, Praetors’ Voice', 20],
      ['Krenko, Mob Boss', 15],
      ['Meren of Clan Nel Toth', 9],
      ['Talrand, Sky Summoner', 4],
      ['Asmoranomardicadaistinaculdacar', 1],
    ].map(([name, damage], at) => ({
      commander:
        (view.players[(player.seat + 1) % view.players.length]?.commanders?.[0]?.object ?? 0) + at * 100_000,
      name: String(name),
      damage: Number(damage),
    }))
  },
  tax: (_, player) => {
    player.commanders = (player.commanders ?? []).map((one) => ({ ...one, casts: 3, tax: 6 }))
  },
  companion: (_, player) => {
    player.companion = { stage: 'Revealed', name: 'Lurrus of the Dream-Den' }
  },
  nolife: (_, player) => effects(player, ['CantGainLife', 'Erebos, God of the Dead']),
  effects: (_, player) =>
    effects(
      player,
      ['CantGainLife', 'Erebos, God of the Dead'],
      [{ Keyword: 'Hexproof' }, 'Leyline of Sanctity'],
      ['SkipsDrawStep', 'Necropotence'],
      [{ Keyword: 'Protection from everything' }, 'Teferi’s Protection'],
      [{ ExtraLandPlays: 2 }, 'Azusa, Lost but Seeking'],
      ['NoMaxHandSize', 'Reliquary Tower'],
    ),
  emblem: ({ put }, player) => {
    const zone = { Command: player.seat }
    const ids = [
      put(player.seat, {
        name: 'Elspeth, Knight-Errant Emblem',
        kind: 'Emblem',
        zone,
        types: [],
        token_rules: ['Artifacts, creatures, enchantments, and lands you control have indestructible.'],
      }),
      put(player.seat, {
        name: 'Teferi, Hero of Dominaria Emblem',
        kind: 'Emblem',
        zone,
        types: [],
        token_rules: ['Whenever you draw a card, exile target permanent an opponent controls.'],
      }),
    ]
    const all = [...(player.command.cards ?? []), ...ids]
    player.command = { count: all.length, cards: all }
  },
  curse: (scene, player) => {
    permanent(scene, player, {
      name: 'Curse of Opulence',
      subtypes: ['Aura', 'Curse'],
      colors: ['Red'],
      attached_player: player.seat,
    })
  },
  crowns: ({ view }, player) => {
    view.turn = { ...view.turn, monarch: view.viewer, initiative: view.viewer }
    player.citys_blessing = true
    player.dungeon = {
      object: 0,
      name: 'Undercity',
      room: 'Throne of the Dead Three',
      text: 'Reveal the top ten cards.',
    }
  },
  speed: (_, player) => {
    player.speed = 3
    player.ring_level = 2
  },
  empty: (scene, player) => {
    yard(scene, player, [])
    scene.view.exile = { count: 0, cards: [] }
  },
  one: (scene, player) => yard(scene, player, [COMMAND]),
  // A graveyard with uses in it, everybody's to see: a flashback and an ability that works from there.
  uses: (scene, player) => yard(scene, player, [LOOTING, PLAIN, SKELETON, COMMAND, LAND]),
  // Cards that ask for a filled graveyard: delirium one type short, threshold reached.
  goals: (scene, player) => {
    yard(scene, player, [LOOTING, PLAIN, SKELETON, LAND, PLAIN, PLAIN, PLAIN])
    const asking = scene.view.objects.filter(
      ({ zone, controller, types }) =>
        zone === 'Battlefield' && controller === player.seat && types.includes('Creature'),
    )
    const cards = asking.slice(0, 2).map(({ id }) => id)
    player.graveyard_goals = [
      { what: 'card types', have: 3, need: 4, cards: cards.slice(0, 1) },
      { what: 'cards', have: 7, need: 7, cards: cards.slice(1) },
    ]
  },
  eighty: (scene, player) =>
    yard(
      scene,
      player,
      Array.from({ length: 80 }, (_, at) =>
        at === 12
          ? LOOTING
          : at === 30
            ? SKELETON
            : at % 9 === 0
              ? LONG
              : at % 3 === 0
                ? PLAIN
                : at % 3 === 1
                  ? COMMAND
                  : LAND,
      ),
    ),
  // Exile: a card to play until the end of turn, one that comes back, a hidden one, an imprinted and a suspended one.
  exile: (scene, player) => {
    const [, back, hidden, imprinted] = exile(scene, player, [
      {
        ...PLAIN,
        playable: [{ player: player.seat, source: 'Light Up the Stage', duration: 'until end of turn' }],
      },
      { ...PLAIN, name: 'Serra Angel', colors: ['White'] },
      { name: '', types: [], face_down: true },
      { name: 'Counterspell', colors: ['Blue'] },
      {
        name: 'Rift Bolt',
        colors: ['Red'],
        types: ['Sorcery'],
        keywords: ['Suspend'],
        counters: [[other('time'), 2]],
      },
    ])
    permanent(scene, player, {
      name: 'Banisher Priest',
      types: ['Creature'],
      colors: ['White'],
      power: 2,
      toughness: 2,
      exiled_with: back === undefined ? [] : [back],
    })
    permanent(scene, player, {
      name: 'Bomat Courier',
      types: ['Artifact'],
      exiled_with: hidden === undefined ? [] : [hidden],
    })
    permanent(scene, player, {
      name: 'Isochron Scepter',
      types: ['Artifact'],
      exiled_with: imprinted === undefined ? [] : [imprinted],
    })
  },
  out: (_, player, place) => {
    if (place === 1) player.lost = 'Poison'
  },
  bank: (_, player) => {
    player.bank = 3
    player.turn_time_ms = 4_000_000
  },
  clock: (_, player) => {
    player.bank = 3
    player.turn_time_ms = 724_000
  },
  mulligan: ({ view }, player) => {
    view.stage = 'Mulligan'
    player.mulligans = 2
    player.mulligan = 'Deciding'
  },
}

/** The worst mix: all of it at once. */
const WORST =
  'name.life3.piles.mana.counters.damage.tax.effects.emblem.curse.crowns.speed.companion.eighty.exile.bank'

/** What `quiet` clears: the fixture's own chips and piles, so a case stands alone. */
function quiet(scene: Scene): void {
  const { view } = scene
  view.exile = { count: 0, cards: [] }
  for (const player of view.players) {
    yard(scene, player, [])
    delete player.commander_damage
    delete player.attraction_deck
    delete player.contraption_deck
    delete player.sprocket_marker
    player.commanders = (player.commanders ?? []).map((one) => ({ ...one, casts: 0, tax: 0 }))
    player.mana = { counts: [0, 0, 0, 0, 0, 0] }
  }
}

/** The fixture with the cases `spec` names on every pod; an unknown name changes nothing. */
export function withPod(fixture: Fixture, spec: string): Fixture {
  const view = structuredClone(fixture.view)
  const names = [...fixture.names]
  let next = FIRST_ID
  const scene: Scene = {
    view,
    names,
    put: (owner, over) => {
      const id = next
      next += 1
      view.objects.push({
        id,
        owner,
        controller: owner,
        zone: 'Exile',
        name: 'Card',
        mana_cost: null,
        supertypes: [],
        types: [],
        subtypes: [],
        colors: [],
        power: null,
        toughness: null,
        abilities: [],
        permanent: null,
        ...over,
      })
      return id
    },
  }
  const cases = spec.split('.').flatMap((name) => (name === 'worst' ? WORST.split('.') : [name]))
  if (cases.includes('quiet')) quiet(scene)
  for (const name of cases) {
    const change = Object.hasOwn(POD_CASES, name) ? POD_CASES[name] : undefined
    for (const player of view.players)
      change?.(scene, player, (player.seat - view.viewer + view.players.length) % view.players.length)
  }
  view.players = withManaNow(view.players, view.objects)
  return { ...fixture, view, names }
}
