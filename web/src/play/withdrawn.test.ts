// Goal: a question asked before the seat held priority and withdrawn leaves the screen, an answer already given to it is no longer in flight, only a play that was not made is said, and a withdrawal of another question or one before the snapshot changes nothing.
import { describe, expect, it } from 'vitest'
import type { Answer, ServerMessage } from '@/protocol/generated'
import { priorityDecision, startSession } from '@/test-utils/harness'

const withdrawn = (decision: number, played: boolean): ServerMessage => ({
  type: 'Withdrawn',
  decision,
  played,
})
const SAID = 'Another player acted first, so your play was not made.'
const PASS: Answer = { Priority: 'Pass' }
const PLAY: Answer = { Priority: { CastSpell: 1 } }

describe('a withdrawn question', () => {
  it('leaves the screen without a word while it is unanswered', () => {
    const h = startSession()
    h.join()
    h.deliver(priorityDecision(7))
    h.deliver(withdrawn(7, false))
    expect(h.state()).toMatchObject({ pending: null, notice: null })
  })

  it.each([
    ['a pass', PASS, false, null],
    ['a play', PLAY, true, SAID],
  ] as const)('gives back %s it was answered with', (_, answer, played, notice) => {
    const h = startSession()
    h.join()
    h.deliver(priorityDecision(7))
    expect(h.session.answer(answer)).toBe(true)
    expect(h.state().answered).toEqual(answer)
    h.deliver(withdrawn(7, played))
    expect(h.state()).toMatchObject({ pending: null, answered: null, notice })
  })

  it('leaves another question alone, and the next one is asked as ever', () => {
    const h = startSession()
    h.join()
    h.deliver(priorityDecision(8))
    h.deliver(withdrawn(7, false))
    expect(h.state().pending).toMatchObject({ id: 8 })
    h.deliver(withdrawn(8, false))
    h.deliver(priorityDecision(9))
    expect(h.state().pending).toMatchObject({ id: 9 })
  })
})
