/** Goal: the log leaves out what only paid for a play (the taps, the mana and the mana abilities of a payment, the tap an ability cost) and the taps of attackers, and keeps every other tap, mana a spell made and what was sacrificed. */
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { Event } from '@/protocol/generated'
import { payingEvents } from './logPaying'

const tap = (object: number): Event => ({ PermanentTapped: { object } })
const mana = (source: number): Event => ({ ManaAdded: { player: 0, mana: 'Red', source } })
const makes = (id: number): Event =>
  ({ ManaAbilityActivated: { player: 0, source: { id, incarnation: 0 }, ability: 0 } }) as unknown as Event
const uses = (id: number): Event =>
  ({ AbilityActivated: { player: 0, source: { id, incarnation: 0 }, ability: 0 } }) as unknown as Event
const spent: Event = { ManaSpent: { player: 0, mana: ['Red'] } }
const cast: Event = { SpellCast: { player: 0, object: 90 } }
const step: Event = { StepBegan: { step: 'EndCombat' } } as Event
const sacrificed: Event = {
  ZoneChanged: { object: 5, from: 'Battlefield', to: { Graveyard: 0 }, cause: 'Sacrificed' },
}
const attack = (...ids: number[]): Event => ({
  AttackersDeclared: { player: 0, attackers: ids.map((id) => [id, { Player: 1 }]) },
})

describe('what only pays', () => {
  it.each<[string, Event[], number[]]>([
    ['a land for a spell', [cast, tap(1), mana(1), makes(1), spent], [1, 2, 3, 4]],
    ['two lands', [tap(1), mana(1), makes(1), tap(2), mana(2), makes(2)], [0, 1, 2, 3, 4, 5]],
    ['a source of two mana', [tap(1), mana(1), mana(1), makes(1)], [0, 1, 2, 3]],
    ['a Treasure', [tap(5), sacrificed, mana(5), makes(5)], [0, 2, 3]],
    ['the tap of an ability', [tap(7), uses(7)], [0]],
    ['an ability without a tap', [uses(7)], []],
    ['the taps of attackers', [attack(3, 4), tap(3), tap(4)], [1, 2]],
    ['a creature tapped beside the attack', [attack(3), tap(3), tap(8)], [1]],
    ['a creature tapped again', [attack(3), tap(3), tap(3)], [1]],
    ['a tap after the attack', [attack(3), step, tap(3)], []],
    ['a tap by an effect', [cast, tap(3)], []],
    ['mana a spell made', [cast, mana(90)], []],
    ['another permanent tapped before an ability', [tap(8), uses(7)], []],
  ])('%s', (_what, events, places) => {
    const log = events.map((event, seq): LogEntry => ({ seq, event: { Public: event } }) as LogEntry)
    expect([...payingEvents(log)].sort((a, b) => a - b)).toEqual(places)
  })
})
