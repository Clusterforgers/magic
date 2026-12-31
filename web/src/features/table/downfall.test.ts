/** Goal: the return question of a commander says what took it from the battlefield (damage and by whom, deathtouch, toughness, a spell or ability that destroyed, exiled, countered, milled or sacrificed it, the legend rule, or what is about to move it), in the viewer's words, and says nothing where the log does not tell. */
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { Event, ZoneCause } from '@/protocol/generated'
import { downfall } from './downfall'
import { voiced } from './speech'

const IT = 1
const CARDS: Record<number, [string, number]> = {
  1: ['Ghalta', 0],
  2: ['Doom Blade', 1],
  3: ['Hill Giant', 2],
  4: ['Typhoid Rats', 1],
  5: ['Wrath of God', 0],
  6: ['Grizzly Bears', 2],
  7: ['Craw Wurm', 2],
}
const names = {
  seat: voiced((seat) => ['Ada', 'Bo', 'Cy'][seat] ?? '?', 0),
  card: (id: number) => CARDS[id]?.[0] ?? 'a card',
  holder: (id: number) => CARDS[id]?.[1],
}
const cast = (object: number): Event =>
  ({ SpellCast: { object, player: CARDS[object]?.[1] ?? 0 } }) as unknown as Event
const begins = (object: number): Event => ({ ResolutionBegan: { object } })
const ends = (object: number): Event => ({ ResolutionEnded: { object, outcome: 'Resolved' } })
const priority: Event = { PriorityGranted: { player: 0 } }
const pass: Event = { PriorityPassed: { player: 0 } }
const hit = (source: number, amount: number, deathtouch = false): Event =>
  ({ DamageDealt: { source, target: { Object: IT }, amount, deathtouch } }) as unknown as Event
const goes = (cause: ZoneCause, exile = false): Event => ({
  ZoneChanged: { object: IT, from: 'Battlefield', to: exile ? 'Exile' : { Graveyard: 0 }, cause },
})
// The engine tells a death by state-based actions as this event alone, without a change of zone.
const dies = (how: 'LethalDamage' | 'Deathtouch' | 'ZeroToughness'): Event => ({
  CreatureDied: { object: IT, cause: how },
})
const log = (events: Event[]): LogEntry[] => events.map((event, seq) => ({ seq, event: { Public: event } }))

describe('what took a commander', () => {
  it.each<[string | null, Event[]]>([
    ["Bo's Doom Blade destroyed it.", [cast(2), priority, begins(2), goes('Destroyed'), ends(2)]],
    ['Your Wrath of God destroyed it.', [cast(5), priority, begins(5), goes('Buried'), ends(5)]],
    ["Bo's Doom Blade exiled it.", [cast(2), begins(2), goes('Exiled', true)]],
    ["It was sacrificed to Bo's Doom Blade.", [cast(2), begins(2), goes('Sacrificed')]],
    ['It was sacrificed.', [priority, goes('Sacrificed')]],
    ["It died to 5 damage from Cy's Hill Giant.", [hit(3, 5), dies('LethalDamage')]],
    [
      "It died to 5 damage from Cy's Hill Giant and Bo's Typhoid Rats.",
      [hit(4, 2), hit(3, 3), dies('LethalDamage')],
    ],
    [
      "It died to 9 damage from Cy's Craw Wurm and 2 others.",
      [hit(3, 2), hit(7, 6), hit(6, 1), dies('LethalDamage')],
    ],
    [
      "It died to 3 damage from Cy's Hill Giant.",
      [hit(7, 6), 'DamageCleared', hit(3, 3), dies('LethalDamage')],
    ],
    ["It died to deathtouch from Bo's Typhoid Rats.", [hit(4, 1, true), dies('Deathtouch')]],
    [
      "Bo's Doom Blade took its toughness to 0.",
      [cast(2), begins(2), ends(2), priority, dies('ZeroToughness')],
    ],
    ["It died to 4 damage from Cy's Hill Giant.", [priority, hit(3, 4), dies('ZeroToughness')]],
    ['Its toughness fell to 0.', [cast(2), begins(2), ends(2), priority, pass, dies('ZeroToughness')]],
    ['You kept another with the same name.', [goes({ StateBased: 'LegendRule' })]],
    [null, [priority]],
    [null, [begins(2), ends(2), priority, goes('Moved')]],
  ])('%s', (said, events) => {
    expect(downfall(log(events), IT, null, names)).toBe(said)
  })

  it('reads a death told as a change of zone the same way', () => {
    const moved = goes({ StateBased: { Died: 'LethalDamage' } })
    expect(downfall(log([hit(3, 5), moved]), IT, null, names)).toBe(
      "It died to 5 damage from Cy's Hill Giant.",
    )
  })

  it('is not told by the death of another creature', () => {
    const other: Event = { CreatureDied: { object: 6, cause: 'LethalDamage' } }
    expect(downfall(log([hit(3, 5), other]), IT, null, names)).toBeNull()
  })

  it('names the card of an ability that did it', () => {
    const put = { AbilityPutOnStack: { object: 90, source: { id: 3, counter: 0 }, controller: 2 } }
    const events = [put as unknown as Event, begins(90), goes('Destroyed')]
    expect(downfall(log(events), IT, null, names)).toBe("Cy's Hill Giant destroyed it.")
  })

  it.each([
    ['hand', "Bo's Doom Blade returns it."],
    ['library', "Bo's Doom Blade takes it."],
    ['exile', "Bo's Doom Blade exiles it."],
  ] as const)('says what is about to put it into %s', (instead, said) => {
    expect(downfall(log([cast(2), priority, begins(2)]), IT, instead, names)).toBe(said)
    expect(downfall(log([cast(2), begins(2), ends(2)]), IT, instead, names)).toBeNull()
  })
})
