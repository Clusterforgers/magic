// Goal: what stands for the whole table and for a seat reads in whole sentences: what a rule that lasts does, with its player named to the others and its end said once, every rule that lasts and every trigger that waits once with a count, durations in the viewer's words, day and night with how they turn, the monarch and the initiative only at the seat that holds them, and a dungeon room with its text and its next rooms.
import { describe, expect, it } from 'vitest'
import type { LastingView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { crownFacts, dayLine, dungeonWords, standingLines } from './standing'

const at = (viewer: number | null) => ({ name: (seat: number) => must(['Ana', 'Bo'][seat]), viewer })
const lasts = (over: Partial<LastingView> = {}): LastingView => ({
  source: 'Silence',
  controller: 1,
  ...over,
})

describe('standingLines', () => {
  it.each<[LastingView, number | null, string, string]>([
    [lasts({ duration: 'until end of turn' }), 0, '', 'Until end of turn'],
    [lasts({ duration: 'until your next turn' }), 0, '', "Until Bo's next turn"],
    [lasts({ duration: 'until your next turn' }), 1, '', 'Until your next turn'],
    [lasts(), null, '', 'For the rest of the game'],
    [
      lasts({ duration: 'until end of turn', text: "your opponents can't cast spells" }),
      0,
      "Bo's opponents can't cast spells.",
      'Until end of turn',
    ],
    [
      lasts({ duration: 'until end of turn', text: "Your opponents can't cast spells this turn." }),
      1,
      "Your opponents can't cast spells this turn.",
      '',
    ],
    [
      lasts({
        duration: 'until your next turn',
        text: "Your life total can't change and you gain protection from everything.",
      }),
      0,
      "Bo's life total can't change and Bo gains protection from everything.",
      "Until Bo's next turn",
    ],
    [lasts({ waits: true, text: 'sacrifice it' }), 0, 'Sacrifice it.', ''],
    [lasts({ waits: true }), 0, 'An ability of it waits to happen.', ''],
    [
      lasts({ waits: true, text: 'That player draws a card.', players: [0] }),
      1,
      'That player draws a card. (Ana)',
      '',
    ],
  ])('%j for viewer %s', (entry, viewer, text, until) => {
    expect(standingLines([entry], at(viewer))).toMatchObject([{ title: 'Silence', text, until, seat: 1 }])
  })

  it('counts equal lines once and keeps every card they name', () => {
    const wait = (id: number) =>
      lasts({ source: 'Sneak Attack', waits: true, text: 'Sacrifice it.', about: [id] })
    const lines = standingLines([wait(4), wait(5), lasts()], at(0))
    expect(lines.map((line) => line.title)).toEqual(['Sneak Attack ×2', 'Silence'])
    expect(lines[0]?.ids).toEqual([4, 5])
  })

  it('says what a rule does to the players rather than the words of its card', () => {
    const entry = lasts({ duration: 'until end of turn', text: 'something longer' })
    const [line] = standingLines([entry], at(0), () => ["Ana can't cast spells."])
    expect(line).toMatchObject({ text: "Ana can't cast spells.", until: 'Until end of turn' })
  })

  it('has no line for a table where nothing lasts', () => {
    expect(standingLines([], at(0))).toEqual([])
    expect(dayLine(undefined)).toBeNull()
    expect(dayLine('Night')).toMatchObject({ title: 'Night' })
    expect(dayLine('Day')).toMatchObject({ title: 'Day' })
  })
})

describe('what a player holds', () => {
  it.each([
    [{}, []],
    [{ monarch: 1 }, []],
    [{ monarch: 0 }, ['monarch']],
    [{ initiative: 0, monarch: 0 }, ['monarch', 'initiative']],
  ])('%j marks seat 0 with %j', (turn, keys) => {
    expect(crownFacts(turn, 0, 'Ana').map((fact) => fact.key)).toEqual(keys)
  })

  it('tells the room and where it goes on', () => {
    const room = { object: 1, name: 'Undercity', room: 'Trap!', text: 'Target player loses 5 life.' }
    expect(dungeonWords('Ana', { ...room, next: ['Archives'] })).toBe(
      'Ana is in Undercity, in the room Trap! Target player loses 5 life. Next: Archives.',
    )
    expect(dungeonWords('Ana', room)).toContain('It is the last room.')
  })
})
