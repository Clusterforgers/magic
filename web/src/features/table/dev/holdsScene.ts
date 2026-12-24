/**
 * `/dev/table?holds=1`: one permanent for each thing a card holds or stands for, on real cards: merged, a copy, exiled
 * until it leaves, imprinted, hideaway, face down, one and four attachments, unattached, paired, a Saga, a Class, a Case,
 * a token with a rule of its own, and a chosen name.
 */
import type { ObjectId, ObjectView, PlayerId } from '@/protocol/generated'
import { realCard } from './doingCards'
import type { Fixture } from './fixture'

const READY = { tapped: false, damage: 0, summoning_sick: false }

/** The fixture with the scene over it. */
export function withHolds(fixture: Fixture): Fixture {
  const { view } = fixture
  const me = view.viewer
  const bo = view.players.map((player) => player.seat).find((seat) => seat !== me) ?? me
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
  const edit = (id: ObjectId, over: Partial<ObjectView>): void => {
    const object = objects.find((one) => one.id === id)
    if (object !== undefined) Object.assign(object, over)
  }
  const card = (name: string) => ({ oracle_id: realCard(name).oracle })

  put(me, 'Gemrazer', {
    keywords: ['Reach', 'Trample'],
    merged: [
      { id: next, name: 'Gemrazer', identity: card('Gemrazer') },
      { id: next + 5000, name: 'Llanowar Elves', identity: card('Llanowar Elves') },
      { id: next + 5001, name: 'Arcbound Ravager', identity: card('Arcbound Ravager') },
    ],
  })
  const angel = put(bo, 'Serra Angel', { zone: 'Exile' })
  edit(angel, { exiled_until: put(me, 'Banisher Priest', { exiled_with: [angel] }) })
  put(me, 'Isochron Scepter', { exiled_with: [put(me, 'Counterspell', { zone: 'Exile' })] })
  put(me, 'Mosswort Bridge', {
    exiled_with: [put(me, 'Craterhoof Behemoth', { zone: 'Exile', face_down: true })],
  })
  put(bo, 'Mosswort Bridge', {
    exiled_with: [
      put(bo, 'Mountain', {
        zone: 'Exile',
        face_down: true,
        name: '',
        types: [],
        identity: undefined,
      }),
    ],
  })
  put(me, 'Willbender', {
    face_down: true,
    mana_cost: null,
    power: 2,
    toughness: 2,
    subtypes: [],
    colors: [],
  })
  put(me, 'Shivan Dragon', {
    keywords: ['Flying'],
    copy: { of: 1, printed: 'Clone', printed_identity: card('Clone') },
  })

  const aura = put(bo, 'Pacifism', { gives: { rules: ['CantAttack', 'CantBlock'] } })
  const calm = put(me, 'Hill Giant', {
    attachments: [aura],
    modifiers: [{ effect: "Can't attack, Can't block", source: 'Pacifism', count: 1, sources: [aura] }],
  })
  edit(aura, { attached_to: calm })

  const hung = [
    put(me, 'Rancor', { gives: { power: 2, keywords: ['Trample'] } }),
    put(me, 'Swiftfoot Boots', { gives: { keywords: ['Hexproof', 'Haste'] } }),
    put(me, 'Skullclamp', { gives: { power: 1, toughness: -1 } }),
    put(bo, 'Vow of Duty', {
      gives: { power: 2, toughness: 2, keywords: ['Vigilance'], rules: ['CantAttackYou'] },
    }),
  ]
  const bearer = put(me, 'Thalia, Guardian of Thraben', {
    power: 7,
    toughness: 2,
    keywords: ['First strike', 'Trample', 'Hexproof', 'Haste', 'Vigilance'],
    attachments: hung,
    modifiers: [
      { effect: '+2/+0, Trample', source: 'Rancor', count: 1, sources: hung.slice(0, 1) },
      { effect: 'Hexproof, Haste', source: 'Swiftfoot Boots', count: 1, sources: hung.slice(1, 2) },
      { effect: '+1/-1', source: 'Skullclamp', count: 1, sources: hung.slice(2, 3) },
      { effect: '+2/+2, Vigilance', source: 'Vow of Duty', count: 1, sources: hung.slice(3) },
    ],
  })
  for (const id of hung) edit(id, { attached_to: bearer })
  put(me, 'Lightning Greaves', { gives: { keywords: ['Haste', 'Shroud'] } })

  const paladin = put(me, 'Silverblade Paladin', { keywords: ['Double strike'] })
  const elves = put(me, 'Llanowar Elves', { keywords: ['Double strike'], paired_with: paladin })
  edit(paladin, { paired_with: elves })

  put(me, 'Binding the Old Gods', { counters: [[{ Other: 'lore' }, 1]] })
  put(me, 'Ranger Class', { permanent: { ...READY, level: 1 } })
  put(me, 'Case of the Crimson Pulse')
  put(me, 'Pithing Needle', { chosen: { Name: 'Arcbound Ravager' } })
  for (let at = 0; at < 2; at += 1) {
    objects.push({
      id: next,
      owner: me,
      controller: me,
      zone: 'Battlefield',
      kind: 'Token',
      name: 'Pest',
      mana_cost: null,
      supertypes: [],
      types: ['Creature'],
      subtypes: ['Pest'],
      colors: ['Black', 'Green'],
      power: 1,
      toughness: 1,
      printed_power: 1,
      printed_toughness: 1,
      abilities: [],
      permanent: READY,
      token_rules: ['When this token dies, you gain 1 life.'],
    })
    next += 1
  }

  const of = (zone: 'Battlefield' | 'Exile') =>
    objects.filter((object) => object.zone === zone).map((object) => object.id)
  const battlefield = [...(view.battlefield.cards ?? []), ...of('Battlefield')]
  const exile = [...(view.exile.cards ?? []), ...of('Exile')]
  return {
    ...fixture,
    view: {
      ...view,
      objects: [...view.objects, ...objects].sort((a, b) => a.id - b.id),
      battlefield: { count: battlefield.length, cards: battlefield },
      exile: { count: exile.length, cards: exile },
      combat: { attackers: [], attackers_declared: false, blockers_declared: [] },
      turn: { ...view.turn, step: 'Main1' },
    },
  }
}
