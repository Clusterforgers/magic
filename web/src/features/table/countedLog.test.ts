// Goal: the log says what a resolution step counted before the lines of what it did ("Oreskos Explorer's ability: the number of players who control more lands than you is 0"), for a step the viewer sees whole or hidden, says nothing for a step that counted nothing, and folds an ability that triggered several times in a row into one line that says how many times; a cast line says the optional costs paid and the alternative cost ("with overload", "kicked twice"), a branch on how the spell was cast is a line of its own with the cards its effects moved ("Desolation Giant was kicked (2 destroyed)"), and counted reasons read from the viewer's side ("you" only for the controller).
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { Counted, EventView, PlayerId } from '@/protocol/generated'
import { hid, pub } from '@/test-utils/turnEvents'
import { branchLine, castWith, countedLine, countedWords, fromSide, triggeredTimes } from './eventText'
import { foldLog } from './logFold'

const NAMES = ['Alice', 'Bo']
const CARDS: Record<number, string> = { 5: 'Oreskos Explorer', 6: 'Soul Warden', 9: 'Fireball' }
const names = {
  seat: (seat: PlayerId) => NAMES[seat] ?? `Seat ${seat}`,
  card: (id: number) => CARDS[id] ?? `Card ${id}`,
  ability: (id: number) => (id === 20 ? 5 : undefined),
}
const logOf = (events: readonly EventView[]): LogEntry[] => events.map((event, seq) => ({ seq, event }))
const fold = (events: readonly EventView[]): string[] =>
  foldLog(logOf(events), names, { seats: [0, 1] }).map((line) => line.text)

const LANDS: Counted = { value: 0, reason: 'the number of players who control more lands than you' }
const CREATURES: Counted = { value: 3, reason: 'the number of creatures you control' }
const X: Counted = { value: 5, reason: 'X' }

const found = pub({ CardsFound: { player: 0, zone: { Library: 0 }, cards: [] } as never })
const stepDone = (amounts?: Counted[]): EventView =>
  pub({ StepDone: { position: [1], bound: [], snapshots: [], ...(amounts && { amounts }) } })

describe('the words of a counted amount', () => {
  it.each([
    [[LANDS], 20, "Oreskos Explorer's ability: the number of players who control more lands than you is 0"],
    [[CREATURES], 20, "Oreskos Explorer's ability: the number of creatures you control is 3"],
    [[X, CREATURES], 9, 'Fireball: X is 5; the number of creatures you control is 3'],
    [[X], undefined, 'The resolution: X is 5'],
  ] as const)('%j counted by %s reads "%s"', (amounts, resolving, text) => {
    expect(countedLine(amounts, resolving, names)).toBe(text)
  })

  it('is no line when nothing was counted', () => {
    expect(countedLine(undefined, 20, names)).toBeNull()
    expect(countedLine([], 20, names)).toBeNull()
  })

  it('reads one amount as its reason and value', () => {
    expect(countedWords(CREATURES)).toBe('the number of creatures you control is 3')
  })
})

describe('a step that counted in the log', () => {
  it.each([
    ['seen whole', stepDone([LANDS])],
    ['hidden from the viewer', hid({ StepDone: { position: [1], amounts: [LANDS] } })],
  ])('goes before the lines of what the step did when %s', (_, done) => {
    expect(fold([pub({ ResolutionBegan: { object: 20 } }), found, done])).toEqual([
      "Oreskos Explorer's ability resolves",
      "Oreskos Explorer's ability: the number of players who control more lands than you is 0",
      'Alice finds no cards',
    ])
  })

  it('stands before each later step of its own', () => {
    const lost = pub({ LifeLost: { player: 1, amount: 3 } })
    expect(
      fold([pub({ ResolutionBegan: { object: 9 } }), lost, stepDone([X]), lost, stepDone([CREATURES])]),
    ).toEqual([
      'Fireball resolves',
      'Fireball: X is 5',
      'Bo loses 3 life',
      'Fireball: the number of creatures you control is 3',
      'Bo loses 3 life',
    ])
  })

  it('adds no line for a step that counted nothing', () => {
    expect(fold([pub({ ResolutionBegan: { object: 9 } }), found, stepDone()])).toEqual([
      'Fireball resolves',
      'Alice finds no cards',
    ])
  })
})

const CAUSE = { subjects: [], snapshots: [], amount: 0 }

describe('an ability that triggered several times', () => {
  const triggered = pub({
    AbilityTriggered: { source: { id: 6, counter: 0 }, ability: 1, controller: 0, cause: CAUSE } as never,
  })
  const other = pub({
    AbilityTriggered: { source: { id: 5, counter: 0 }, ability: 0, controller: 0, cause: CAUSE } as never,
  })
  const onStack = pub({
    AbilityPutOnStack: { object: 30, source: { id: 6, counter: 0 }, controller: 0, ability: 1 } as never,
  })

  it.each([1, 2, 3, 5])('says it triggered %i times in one line', (times) => {
    const lines = fold(Array.from({ length: times }, () => triggered))
    expect(lines).toEqual([
      times === 1 ? "Soul Warden's ability triggers" : `Soul Warden's ability triggers ${times} times`,
    ])
  })

  it('counts on across the ability that goes on the stack between, but not across another ability', () => {
    expect(fold([triggered, onStack, triggered, other, triggered])).toEqual([
      "Soul Warden's ability triggers 2 times",
      "Oreskos Explorer's ability triggers",
      "Soul Warden's ability triggers",
    ])
  })

  it('keeps the words after "triggers"', () => {
    expect(triggeredTimes('The Ring triggers (Bo): it tempts you', 2)).toBe(
      'The Ring triggers 2 times (Bo): it tempts you',
    )
    expect(triggeredTimes("Soul Warden's ability triggers", 1)).toBe("Soul Warden's ability triggers")
  })
})

describe('how a spell was cast', () => {
  it.each([
    [undefined, ''],
    [[], ''],
    [['kicked'], ', kicked'],
    [['with overload', 'kicked twice', 'with buyback'], ', with overload, kicked twice and with buyback'],
    [
      ['paying {1} for "Destroy target artifact"', 'paying {2} for "Draw two cards"'],
      ', paying {1} for "Destroy target artifact" and paying {2} for "Draw two cards"',
    ],
  ] as const)('paid %j reads "%s"', (paid, words) => {
    expect(castWith(paid)).toBe(words)
  })

  it('stands on the cast line from the note after it, after the targets, and the note is no line of its own', () => {
    const cast = pub({ SpellCast: { player: 0, object: 9, choices: { targets: [[{ Player: 1 }]] } } })
    const paid = pub({ SpellPaid: { object: 9, words: ['with overload', 'kicked 3 times'] } })
    expect(fold([cast, paid])).toEqual([
      'Alice casts Fireball targeting Bo, with overload and kicked 3 times',
    ])
    expect(fold([cast])).toEqual(['Alice casts Fireball targeting Bo'])
    // A spree's modes are words of the same note.
    const spree = pub({ SpellPaid: { object: 9, words: ['paying {1} for "Destroy target artifact"'] } })
    expect(fold([cast, spree])).toEqual([
      'Alice casts Fireball targeting Bo, paying {1} for "Destroy target artifact"',
    ])
  })
})

describe('a branch on how the spell was cast', () => {
  const branch = (text: string): EventView =>
    pub({ StepDone: { position: [0, 0], bound: [], snapshots: [], branch: text } })
  const destroyed = (object: number): EventView =>
    pub({ ZoneChanged: { object, from: 'Battlefield', to: { Graveyard: 1 }, cause: 'Destroyed' } as never })

  it.each([
    [{}, 'Desolation Giant was kicked'],
    [{ destroyed: 13 }, 'Desolation Giant was kicked (13 destroyed)'],
    [{ destroyed: 2, sacrificed: 1 }, 'Desolation Giant was kicked (2 destroyed, 1 sacrificed)'],
  ])('with %j moved reads "%s"', (tally, text) => {
    expect(branchLine('Desolation Giant was kicked', tally)).toBe(text)
  })

  it('is a line of its own that counts the cards its resolution destroys, until the resolution ends', () => {
    const lines = fold([
      pub({ ResolutionBegan: { object: 9 } }),
      branch('Fireball was kicked'),
      destroyed(31),
      destroyed(32),
      stepDone(),
      pub({ ResolutionEnded: { object: 9, outcome: 'Resolved' } as never }),
      destroyed(33),
    ])
    expect(lines.slice(0, 2)).toEqual(['Fireball resolves', 'Fireball was kicked (2 destroyed)'])
  })
})

describe('a counted reason from the viewer side', () => {
  it.each([
    ['the number of creatures you control', 'the number of creatures Bo controls'],
    ['your life total', "Bo's life total"],
    ["the life you've gained this turn", 'the life Bo has gained this turn'],
    ['the damage dealt to your opponents this turn', "the damage dealt to Bo's opponents this turn"],
    [
      'the number of players who control more lands than you',
      'the number of players who control more lands than Bo',
    ],
    ['the number of cards in your graveyard', "the number of cards in Bo's graveyard"],
    ['X', 'X'],
  ])('"%s" reads "%s" for another seat', (reason, words) => {
    expect(fromSide(reason, 'Bo')).toBe(words)
    expect(fromSide(reason, undefined)).toBe(reason)
  })

  const castBy = (player: PlayerId): EventView[] => [
    pub({ SpellCast: { player, object: 9 } }),
    pub({ ResolutionBegan: { object: 9 } }),
    stepDone([CREATURES]),
  ]

  it.each([
    [0, 1, 'Fireball: the number of creatures Bo controls is 3'],
    [1, 1, 'Fireball: the number of creatures you control is 3'],
    [null, 0, 'Fireball: the number of creatures Alice controls is 3'],
  ] as const)('viewer %s reads the step of seat %i as "%s"', (viewer, caster, text) => {
    const lines = foldLog(logOf(castBy(caster)), names, { seats: [0, 1], viewer }).map((line) => line.text)
    expect(lines).toContain(text)
  })
})
