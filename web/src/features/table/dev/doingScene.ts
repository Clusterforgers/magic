/**
 * `/dev/table?doing=1`: what resolved abilities leave behind, on real cards: values chosen for a permanent, cards held in
 * exile or playable from it, lost and granted abilities, restrictions and goad, counters of many kinds, stolen
 * permanents, copies, a crowd of tokens that are nearly equal, waiting triggers, rules that last, and the marks of a
 * player (monarch, initiative, city's blessing, the Ring, a dungeon, speed, an emblem) at night. With `bare=1` the
 * battlefields are empty and only the marks of the table and its players stand.
 */
import type {
  LastingView,
  ModifierView,
  ObjectId,
  ObjectView,
  PlayerId,
  PlayerView,
} from '@/protocol/generated'
import { realCard } from './doingCards'
import type { Fixture } from './fixture'

/** The permanents per seat under the scene: enough lands to play with, room for the scene. */
export const DOING_BASE_PERMANENTS = 6

const READY = { tapped: false, damage: 0, summoning_sick: false }
const END = 'until end of turn'

const changed = (effect: string, source: string, over: Partial<ModifierView> = {}): ModifierView => ({
  effect,
  source,
  count: 1,
  ...over,
})

/** The fixture with the scene over it. */
export function withDoing(fixture: Fixture): Fixture {
  const { view } = fixture
  const me = view.viewer
  const seats = view.players.map((player) => player.seat)
  const rival = (at: number): PlayerId =>
    seats[(seats.indexOf(me) + 1 + (at % (seats.length - 1))) % seats.length] ?? me
  const bo = rival(0)
  let next = Math.max(0, ...view.objects.map((object) => object.id)) + 1
  const objects: ObjectView[] = []
  const put = (seat: PlayerId, name: string, over: Partial<ObjectView> = {}): ObjectId => {
    const { view: printed, oracle } = realCard(name)
    const id = next
    next += 1
    objects.push({
      id,
      owner: seat,
      controller: seat,
      zone: 'Battlefield',
      identity: { oracle_id: oracle },
      abilities: [],
      permanent: over.zone === undefined ? READY : null,
      ...printed,
      ...over,
    })
    return id
  }
  const token = (over: Partial<ObjectView>): void => {
    objects.push({
      id: next,
      owner: me,
      controller: me,
      zone: 'Battlefield',
      kind: 'Token',
      name: 'Soldier',
      mana_cost: null,
      supertypes: [],
      types: ['Creature'],
      subtypes: ['Soldier'],
      colors: ['White'],
      power: 1,
      toughness: 1,
      printed_power: 1,
      printed_toughness: 1,
      abilities: [],
      permanent: READY,
      ...over,
    })
    next += 1
  }
  const edit = (id: ObjectId, over: Partial<ObjectView>): void => {
    const object = objects.find((one) => one.id === id)
    if (object !== undefined) Object.assign(object, over)
  }

  // Values chosen for a permanent: a color, a creature type, a card name, a player and a word.
  put(me, "Painter's Servant", { chosen: { Color: 'Blue' } })
  put(me, 'Cavern of Souls', { chosen: { CreatureType: 'Elf' } })
  put(bo, 'Pithing Needle', { chosen: { Name: 'Arcbound Ravager' } })
  put(me, 'Stuffy Doll', { chosen: { Player: bo }, keywords: ['Indestructible'] })
  put(me, 'Outpost Siege', { chosen: { Word: 'Khans' } })

  // Cards held in exile by a permanent.
  const angel = put(bo, 'Serra Angel', { zone: 'Exile' })
  edit(angel, { exiled_until: put(me, 'Banisher Priest', { exiled_with: [angel] }) })
  const imprinted = put(me, 'Counterspell', { zone: 'Exile' })
  put(me, 'Isochron Scepter', { exiled_with: [imprinted] })

  // Cards that may be played from exile, by whom and until when; one is face down, one is suspended.
  const impulse = {
    player: me,
    source: 'Light Up the Stage',
    duration: 'until the end of your next turn',
    by: me,
  }
  put(me, 'Lightning Bolt', { zone: 'Exile', playable: [impulse] })
  put(me, 'Mountain', { zone: 'Exile', playable: [impulse] })
  const gonti = put(bo, 'Gonti, Lord of Luxury', { keywords: ['Deathtouch'] })
  const taken = put(me, 'Path to Exile', {
    zone: 'Exile',
    name: '',
    mana_cost: null,
    types: [],
    colors: [],
    face_down: true,
    playable: [{ player: bo, source: 'Gonti, Lord of Luxury', id: gonti }],
  })
  edit(taken, { identity: undefined })
  edit(gonti, { exiled_with: [taken] })
  put(bo, 'Ancestral Vision', { zone: 'Exile', counters: [[{ Other: 'time' }, 3]] })

  // Stolen permanents: one until end of turn, one by an Aura.
  put(bo, 'Shivan Dragon', {
    controller: me,
    keywords: ['Flying', 'Haste'],
    modifiers: [changed('Control changed, Haste', 'Act of Treason', { duration: END })],
  })
  const titan = put(bo, 'Frost Titan', { controller: me })
  const magic = put(me, 'Control Magic', { attached_to: titan, gives: { rules: ['SetController'] } })
  edit(titan, {
    attachments: [magic],
    modifiers: [changed('Control changed', 'Control Magic', { sources: [magic] })],
  })

  // A copy, and a creature that leaves at the end of the turn.
  const hoof = put(rival(1), 'Craterhoof Behemoth', { keywords: ['Haste'] })
  const clone = put(me, 'Craterhoof Behemoth', {
    copy: { of: hoof, printed: 'Clone', printed_identity: { oracle_id: realCard('Clone').oracle } },
    identity: { oracle_id: realCard('Clone').oracle },
    keywords: ['Haste'],
  })
  edit(clone, { modifiers: [changed('Copy of Craterhoof Behemoth', 'Clone', { sources: [clone] })] })
  const sneak = put(me, 'Sneak Attack')
  const eldrazi = put(me, 'Emrakul, the Aeons Torn', {
    keywords: ['Flying', 'Haste', 'Annihilator 6'],
    modifiers: [changed('Haste', 'Sneak Attack', { sources: [sneak] })],
  })

  // Many kinds of counters on one creature.
  put(me, 'Arcbound Ravager', {
    power: 3,
    toughness: 3,
    counters: [
      ['+1/+1', 3],
      [{ Other: 'flying' }, 1],
      [{ Other: 'oil' }, 4],
      [{ Other: 'shield' }, 1],
      [{ Other: 'stun' }, 2],
    ],
    keywords: ['Flying'],
  })

  // Restrictions, goad and lost abilities on the rivals' creatures.
  put(bo, 'Goblin Guide', {
    keywords: ['Haste'],
    modifiers: [
      changed('Goaded by', 'Disrupt Decorum', { players: [me], duration: 'until your next turn', by: me }),
    ],
  })
  const giant = put(bo, 'Hill Giant', { power: 5, toughness: 5, keywords: ['Vigilance'] })
  const vow = put(me, 'Vow of Duty', {
    attached_to: giant,
    gives: { power: 2, toughness: 2, keywords: ['Vigilance'], rules: ['CantAttackYou'] },
  })
  edit(giant, {
    attachments: [vow],
    modifiers: [changed("+2/+2, Vigilance, Can't attack", 'Vow of Duty', { players: [me], sources: [vow] })],
  })
  put(rival(1), 'Kitchen Finks', {
    power: 1,
    toughness: 1,
    colors: ['Blue'],
    subtypes: ['Frog'],
    modifiers: [
      changed('Loses all abilities, Is blue, Is Frog, Base power and toughness 1/1', 'Turn to Frog', {
        duration: END,
      }),
    ],
  })
  put(rival(1), 'Llanowar Elves', {
    modifiers: [
      changed("Doesn't untap", 'Frost Titan', { duration: END }),
      changed("Can't block", 'Goblin Guide', { duration: END }),
    ],
    permanent: { ...READY, tapped: true },
  })
  const thalia = put(rival(2), 'Thalia, Guardian of Thraben', { keywords: ['First strike'] })
  put(rival(2), 'Propaganda')

  // A crowd of tokens that are nearly equal.
  for (let at = 0; at < 6; at += 1) token({})
  for (let at = 0; at < 3; at += 1) token({ permanent: { ...READY, tapped: true } })
  for (let at = 0; at < 2; at += 1) token({ permanent: { ...READY, summoning_sick: true } })
  for (let at = 0; at < 2; at += 1) token({ counters: [['+1/+1', 1]], power: 2, toughness: 2 })
  token({
    keywords: ['Flying'],
    modifiers: [changed('Flying', 'Shivan Dragon', { duration: END })],
  })
  token({ modifiers: [changed("Can't block", 'Goblin Guide', { duration: END })] })

  const emblem: ObjectView = {
    ...(objects.find((object) => object.id === sneak) as ObjectView),
    id: next,
    kind: 'Emblem',
    name: 'Teferi, Hero of Dominaria',
    zone: { Command: me },
    types: [],
    colors: [],
    mana_cost: null,
    permanent: null,
    identity: undefined,
    rules_text: 'Whenever you draw a card, exile target permanent an opponent controls.',
  }
  next += 1
  objects.push(emblem)

  const lasting: LastingView[] = [
    {
      source: 'Sneak Attack',
      id: sneak,
      controller: me,
      waits: true,
      text: 'At the beginning of the next end step, sacrifice Emrakul, the Aeons Torn.',
      about: [eldrazi],
    },
    {
      source: 'Silence',
      controller: me,
      duration: END,
      text: "Your opponents can't cast spells this turn.",
    },
    {
      source: 'Fog',
      controller: me,
      duration: END,
      text: 'Prevent all combat damage that would be dealt this turn.',
    },
  ]

  const bearer = objects.find((object) => object.name === 'Banisher Priest')?.id
  const players = view.players.map((player): PlayerView => {
    const mine = player.seat === me
    const base: PlayerView = mine
      ? {
          ...player,
          ring_level: 2,
          ...(bearer === undefined ? {} : { ring_bearer: bearer }),
          command: {
            count: player.command.count + 1,
            cards: [...(player.command.cards ?? []), emblem.id],
          },
          dungeon: {
            object: 0,
            name: 'Undercity',
            room: 'Trap!',
            text: 'Target player loses 5 life.',
            next: ['Archives', 'Catacombs'],
          },
        }
      : {
          ...player,
          effects: ['CantCastSpells'],
          sources: [{ effect: 'CantCastSpells', source: 'Silence', duration: END }],
        }
    if (player.seat === bo) return { ...base, citys_blessing: true, speed: 3 }
    return base
  })

  // The viewer's spells cost more under Thalia.
  const hand = new Set(view.players.find((player) => player.seat === me)?.hand.cards ?? [])
  const taxed = view.objects.map((object) =>
    hand.has(object.id) && !object.types.includes('Creature') && !object.types.includes('Land')
      ? {
          ...object,
          modifiers: [changed('Costs {1} more', 'Thalia, Guardian of Thraben', { sources: [thalia] })],
        }
      : object,
  )
  const field = objects.filter((object) => object.zone === 'Battlefield').map((object) => object.id)
  const exiled = objects.filter((object) => object.zone === 'Exile').map((object) => object.id)
  const battlefield = [...(view.battlefield.cards ?? []), ...field]
  const exile = [...(view.exile.cards ?? []), ...exiled]
  const attacked = new Set(view.combat.attackers.map((attacker) => attacker.object))
  return {
    ...fixture,
    view: {
      ...view,
      objects: [
        ...taxed.map((object) =>
          attacked.has(object.id) && object.permanent !== null
            ? { ...object, permanent: { ...object.permanent, tapped: false } }
            : object,
        ),
        ...objects,
      ].sort((a, b) => a.id - b.id),
      players,
      battlefield: { count: battlefield.length, cards: battlefield },
      exile: { count: exile.length, cards: exile },
      combat: { attackers: [], attackers_declared: false, blockers_declared: [] },
      turn: {
        ...view.turn,
        step: 'Main1',
        day_night: 'Night',
        monarch: bo,
        initiative: me,
      },
      lasting,
    },
  }
}
