// Goal: the log says what a resolution step counted before the lines of what it did ("An ability of Oreskos Explorer: the number of players who control more lands than you is 0"), for a step the viewer sees whole or hidden, says nothing for a step that counted nothing, and folds an ability that triggered several times in a row into one line that says how many times.
import { describe, expect, it } from 'vitest'
import type { LogEntry } from '@/play/store'
import type { Counted, EventView, PlayerId } from '@/protocol/generated'
import { hid, pub } from '@/test-utils/turnEvents'
import { countedLine, countedWords, triggeredTimes } from './eventText'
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
    [
      [LANDS],
      20,
      'An ability of Oreskos Explorer: the number of players who control more lands than you is 0',
    ],
    [[CREATURES], 20, 'An ability of Oreskos Explorer: the number of creatures you control is 3'],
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
      'An ability of Oreskos Explorer begins to resolve',
      'An ability of Oreskos Explorer: the number of players who control more lands than you is 0',
      'Alice finds no cards',
    ])
  })

  it('stands before each later step of its own', () => {
    const lost = pub({ LifeLost: { player: 1, amount: 3 } })
    expect(
      fold([pub({ ResolutionBegan: { object: 9 } }), lost, stepDone([X]), lost, stepDone([CREATURES])]),
    ).toEqual([
      'Fireball begins to resolve',
      'Fireball: X is 5',
      'Bo loses 3 life',
      'Fireball: the number of creatures you control is 3',
      'Bo loses 3 life',
    ])
  })

  it('adds no line for a step that counted nothing', () => {
    expect(fold([pub({ ResolutionBegan: { object: 9 } }), found, stepDone()])).toEqual([
      'Fireball begins to resolve',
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
      times === 1
        ? 'An ability of Soul Warden triggers'
        : `An ability of Soul Warden triggers ${times} times`,
    ])
  })

  it('counts on across the quiet lines between, but not across another ability', () => {
    expect(fold([triggered, onStack, triggered, other, triggered])).toEqual([
      'An ability of Soul Warden triggers 2 times',
      'An ability of Soul Warden goes on the stack',
      'An ability of Oreskos Explorer triggers',
      'An ability of Soul Warden triggers',
    ])
  })

  it('keeps the words after "triggers"', () => {
    expect(triggeredTimes('The Ring triggers (Bo): it tempts you', 2)).toBe(
      'The Ring triggers 2 times (Bo): it tempts you',
    )
    expect(triggeredTimes('An ability of Soul Warden triggers', 1)).toBe('An ability of Soul Warden triggers')
  })
})
