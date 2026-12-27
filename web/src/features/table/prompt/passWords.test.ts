// Goal: the primary button passes once and says what that does now, in plain words and never "pass priority" or "End turn": over a spell it resolves it, on the viewer's turn it names the next step (the last window has no primary button, only "End turn"), on anybody else's it continues; the table covers every step and both turn owners, and the words of the yields and of the situation read off the table are fixed too, "End turn" is drawn wherever a yield can run and always in the last window, and Enter ends the turn except under Full Control.
import { describe, expect, it } from 'vitest'
import { initialPlayState } from '@/play/store'
import type { PlayState } from '@/play/store'
import type { Step, YieldUntil } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { buildFixture } from '../dev/fixture'
import { fixtureState } from '../dev/devGame'
import { STEP_LABEL } from '../turnText'
import {
  endTurnShown,
  endTurnWords,
  enterYields,
  KEY_LEGEND,
  lastWindow,
  passSituation,
  primaryDescription,
  primaryLabel,
  RESOLVE_ALL_FROM,
  resolveAllShown,
  YIELD_WORDS,
} from './passWords'
import type { PassSituation } from './passWords'

const STEPS = Object.keys(STEP_LABEL) as Step[]

/** What the primary button says on the viewer's own turn with an empty stack, by the step it is pressed in. */
const OWN_TURN: Record<Step, string | null> = {
  Untap: 'Next: Upkeep',
  Upkeep: 'Next: Draw',
  Draw: 'Next: Precombat main',
  Main1: 'Next: Combat',
  BeginCombat: 'Next: Declare attackers',
  DeclareAttackers: 'Next: Declare blockers',
  DeclareBlockers: 'Next: Combat damage',
  FirstStrikeDamage: 'Next: Combat damage',
  CombatDamage: 'Next: End of combat',
  EndCombat: 'Next: Postcombat main',
  Main2: 'Next: End step',
  End: null,
  Cleanup: null,
}

const situation = (step: Step, yourTurn: boolean, top: string | null = null): PassSituation => ({
  step,
  yourTurn,
  top,
})

/** Every step, for both turn owners, with an empty stack and with a spell on it. */
const CASES = STEPS.flatMap((step) =>
  [true, false].flatMap((yourTurn) =>
    [null, 'Lightning Bolt'].map((top): [Step, boolean, string | null] => [step, yourTurn, top]),
  ),
)

describe('the primary button', () => {
  it('has a row for every step of the turn', () => {
    expect(Object.keys(OWN_TURN).sort()).toEqual([...STEPS].sort())
    expect(STEPS).toHaveLength(13)
  })

  it.each(STEPS)('on your own turn in %s with an empty stack it names what comes next', (step) => {
    expect(primaryLabel(situation(step, true))).toBe(OWN_TURN[step])
  })

  it.each(STEPS)(
    'on anybody else’s turn in %s it says Continue, and at the attack what comes next',
    (step) => {
      const words = step === 'DeclareAttackers' || step === 'DeclareBlockers' ? OWN_TURN[step] : 'Continue'
      expect(primaryLabel(situation(step, false))).toBe(words)
    },
  )

  it.each(STEPS.flatMap((step) => [true, false].map((yourTurn): [Step, boolean] => [step, yourTurn])))(
    'over a spell on the stack in %s (your turn: %s) it resolves the top one by name',
    (step, yourTurn) => {
      expect(primaryLabel(situation(step, yourTurn, 'Lightning Bolt'))).toBe('Resolve Lightning Bolt')
    },
  )

  it('uses the name as it is, however long', () => {
    const name = "Sword of Fire and Ice's Sibling, the Very Long-Named Enchantment"
    expect(primaryLabel(situation('Main2', true, name))).toBe(`Resolve ${name}`)
  })

  it('writes the short form a dock without room for whole words has, the width of the button the same whatever is on the stack', () => {
    expect(primaryLabel(situation('Main1', true, 'Lightning Bolt'), 'short')).toBe('Resolve')
    expect(primaryLabel(situation('Main1', true, 'Sword of Fire and Ice'), 'short')).toBe('Resolve')
    expect(primaryLabel(situation('Main1', false, 'Lightning Bolt'), 'compact')).toBe('Resolve')
    expect(primaryLabel(situation('Main1', false, 'Lightning Bolt'), 'full')).toBe('Resolve Lightning Bolt')
  })

  it.each(STEPS)(
    'in %s the short form names what comes next in a word or two, and none is longer than the whole one',
    (step) => {
      const whole = primaryLabel(situation(step, true), 'full') ?? ''
      for (const form of ['short', 'compact'] as const) {
        const short = primaryLabel(situation(step, true), form)
        if (short === null) {
          expect(whole).toBe('')
          continue
        }
        expect(short.length).toBeLessThanOrEqual(whole.length)
        // The widest label of the short dock: "Next: End combat" and "Next: Attackers" set the width the hand dock is held to.
        expect(short.length).toBeLessThanOrEqual('Next: End combat'.length)
        expect(short.startsWith('Next: ')).toBe(true)
      }
    },
  )

  it('keeps every other label the same in every form', () => {
    for (const form of ['full', 'short', 'compact'] as const) {
      expect(primaryLabel(situation('Upkeep', false), form)).toBe('Continue')
      expect(primaryLabel(situation('End', true), form)).toBeNull()
      expect(primaryLabel(situation('Main1', true), form)).toBe('Next: Combat')
      expect(primaryLabel(situation('Draw', true), form)).toBe(
        form === 'full' ? 'Next: Precombat main' : 'Next: Main 1',
      )
    }
  })

  it.each(STEPS.flatMap((step) => [true, false].map((yourTurn): [Step, boolean] => [step, yourTurn])))(
    'in %s (your turn: %s) never says "pass priority" or "End turn", with or without a spell',
    (step, yourTurn) => {
      for (const top of [null, 'Giant Growth']) {
        for (const form of ['full', 'short', 'compact'] as const) {
          const label = primaryLabel(situation(step, yourTurn, top), form)
          if (label === null) continue
          expect(label).not.toMatch(/pass|end turn/i)
          expect(label.trim()).not.toBe('')
        }
      }
    },
  )

  it('is missing only in the last window of your own turn, over an empty stack', () => {
    const missing = CASES.filter(
      ([step, yourTurn, top]) => primaryLabel(situation(step, yourTurn, top)) === null,
    )
    expect(missing).toEqual([
      ['End', true, null],
      ['Cleanup', true, null],
    ])
    expect(missing.every(([step, yourTurn, top]) => lastWindow(situation(step, yourTurn, top)))).toBe(true)
    expect(CASES.filter(([step, yourTurn, top]) => lastWindow(situation(step, yourTurn, top)))).toEqual(
      missing,
    )
  })
})

describe('the End turn button', () => {
  it('names the turn it passes: the viewer’s own is ended, another player’s is not theirs to end', () => {
    expect(endTurnWords(true).action).toBe('End turn')
    expect(endTurnWords(false).action).toBe('Pass turn')
    expect(endTurnWords(false).description).toBe(endTurnWords(true).description)
  })

  it.each(CASES)('is drawn whenever Full Control is off: %s, your turn %s, top %s', (step, yourTurn, top) => {
    expect(endTurnShown(situation(step, yourTurn, top), false)).toBe(true)
  })

  it.each(CASES)(
    'under Full Control is drawn only in the last window, where it is the only way on: %s, your turn %s, top %s',
    (step, yourTurn, top) => {
      const here = situation(step, yourTurn, top)
      expect(endTurnShown(here, true)).toBe(lastWindow(here))
    },
  )

  it('stands beside "Resolve" over a stack in the end step of your own turn, as a button of its own', () => {
    const here = situation('End', true, 'Lightning Bolt')
    expect(primaryLabel(here)).toBe('Resolve Lightning Bolt')
    expect(endTurnShown(here, false)).toBe(true)
  })
})

describe('what a screen reader is told', () => {
  it('says the button passes priority, and what then happens to a spell', () => {
    expect(primaryDescription(situation('Main1', true))).toBe('Passes priority.')
    expect(primaryDescription(situation('Main1', false, 'Lightning Bolt'))).toBe(
      'Passes priority; if nobody responds, Lightning Bolt resolves.',
    )
  })

  // `MyTurnThrough` skips opponents' stack objects and asks only real choices, so it is not asked again for them.
  it.each(
    Object.entries(YIELD_WORDS).filter(([until]) => until !== 'MyTurnThrough') as [
      YieldUntil,
      (typeof YIELD_WORDS)[YieldUntil],
    ][],
  )('%s has an action, a line for the table and a description', (_until, words) => {
    expect(words.action).not.toMatch(/priority/i)
    expect(words.passing).toMatch(/^Passing until /)
    expect(words.description).toMatch(/^Passes priority/)
    expect(words.description).toMatch(/asked again if an opponent adds to/)
  })

  it('words the pass until my turn yield as one that asks only real choices', () => {
    const words = YIELD_WORDS.MyTurnThrough
    expect(words.action).not.toMatch(/priority/i)
    expect(words.passing).toMatch(/^Passing until your turn/)
    expect(words.description).toMatch(/only asks when you have a real choice/)
  })

  it('words the three yields as the table, the menu and the indicator show them', () => {
    expect(YIELD_WORDS.Resolve.action).toBe('Resolve all')
    expect(YIELD_WORDS.EndOfTurn.action).toBe('End turn')
    expect(YIELD_WORDS.MyTurn.action).toBe('Pass until my next turn')
    expect(YIELD_WORDS.EndOfTurn.passing).toBe('Passing until the end of turn')
    expect(YIELD_WORDS.Resolve.passing).toBe('Passing until the stack is empty')
    expect(YIELD_WORDS.MyTurn.passing).toBe('Passing until your next turn')
  })
})

describe('what the controls read off the table', () => {
  const fixture = buildFixture({ seats: 2 })
  const state = (): PlayState => fixtureState(fixture)

  it('reads the step, whose turn it is and the top of the stack', () => {
    const read = passSituation(state())
    expect(read.step).toBe(fixture.view.turn.step)
    expect(read.yourTurn).toBe(fixture.view.turn.active === fixture.view.viewer)
    const topId = must(fixture.view.stack.cards?.at(-1))
    expect(read.top).toBe(must(fixture.view.objects.find((object) => object.id === topId)).name)
  })

  it('knows when it is the viewer’s turn', () => {
    const own = buildFixture({ seats: 2, active: 0 })
    expect(passSituation(fixtureState(own)).yourTurn).toBe(true)
    const other = buildFixture({ seats: 2, active: 1 })
    expect(passSituation(fixtureState(other)).yourTurn).toBe(false)
  })

  it('has no top when the stack is empty', () => {
    const next = state()
    const emptied = clone(must(next.view))
    emptied.stack = { count: 0, cards: [] }
    expect(passSituation({ ...next, view: emptied }).top).toBeNull()
  })

  it('has no top for a stack object it cannot name, and falls back to the first step before there is a table', () => {
    const next = state()
    const strange = clone(must(next.view))
    strange.stack = { count: 1, cards: [999_999] }
    expect(passSituation({ ...next, view: strange }).top).toBeNull()
    expect(passSituation(initialPlayState())).toEqual({ step: 'Main1', yourTurn: false, top: null })
  })
})

describe('what Enter does', () => {
  it('asks for the end-of-turn yield unless Full Control is on, where it passes once', () => {
    expect(enterYields(false)).toBe(true)
    expect(enterYields(true)).toBe(false)
  })

  it('has a legend for the menu that names both keys and never says "pass priority"', () => {
    expect(KEY_LEGEND).toContain('Space')
    expect(KEY_LEGEND).toContain('Enter')
    expect(KEY_LEGEND).not.toMatch(/priority/i)
  })
})

describe('"Resolve all"', () => {
  it.each([
    [0, false, false],
    [1, false, false],
    [2, false, true],
    [3, false, true],
    [12, false, true],
    [2, true, false],
    [3, true, false],
  ])('over a stack of %i (Full Control %s) is offered: %s', (count, fullControl, shown) => {
    expect(resolveAllShown(count, fullControl)).toBe(shown)
  })

  it('starts at two objects and says that a trigger of your own stops it', () => {
    expect(RESOLVE_ALL_FROM).toBe(2)
    expect(YIELD_WORDS.Resolve.description).toMatch(/trigger of yours/)
  })
})
