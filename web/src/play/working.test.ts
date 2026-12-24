// Goal: a move the table cannot finish leaves the seat where it was: its prompt opens again with the same decision, a manual action hears why, another seat's answer in flight stays in flight, and the store follows the stages of the work.
import { describe, expect, it, vi } from 'vitest'
import type { ServerMessage, WorkStage } from '@/protocol/generated'
import { priorityDecision, startSession } from '@/test-utils/harness'

const working = (stage: WorkStage): ServerMessage => ({ type: 'Working', stage })
const unfinished: ServerMessage = { type: 'Error', code: 'Unfinished', message: 'Taken back.' }

function connected() {
  const h = startSession()
  h.join()
  h.deliver(priorityDecision(7))
  return h
}

describe('a long move', () => {
  it.each<[WorkStage[], 'Started' | 'GaveUp' | null]>([
    [['Started'], 'Started'],
    [['Started', 'Done'], null],
    [['Started', 'GaveUp'], 'GaveUp'],
    [['Started', 'GaveUp', 'Started'], 'Started'],
  ])('%j leaves the table at %s', (stages, left) => {
    const h = connected()
    for (const stage of stages) h.deliver(working(stage))
    expect(h.state().working).toBe(left)
    h.session.dismissWorking()
    expect(h.state().working).toBeNull()
  })

  it.each([[true], [false]])(
    'opens the prompt again when it is taken back (heard of the work: %s)',
    (heard) => {
      const h = connected()
      expect(h.session.answer({ Priority: 'Pass' })).toBe(true)
      expect(h.state().pending).toBeNull()
      if (heard) {
        h.deliver(working('Started'))
        h.deliver(working('GaveUp'))
      }
      h.deliver(unfinished)
      h.deliver(priorityDecision(7))
      expect(h.state()).toMatchObject({
        pending: { id: 7 },
        answered: null,
        notice: 'Taken back.',
        working: null,
      })
      expect(h.session.answer({ Priority: 'Pass' })).toBe(true)
      expect(h.sentOf('Answer')).toHaveLength(2)
    },
  )

  it("keeps an answer in flight when another seat's move is taken back", () => {
    const h = connected()
    h.session.answer({ Priority: 'Pass' })
    h.deliver(working('Started'))
    h.deliver(working('GaveUp'))
    h.deliver(priorityDecision(7))
    expect(h.state()).toMatchObject({ pending: null, notice: null, working: 'GaveUp' })
  })

  it('tells the sender of a manual action why, and shows no second notice', () => {
    const h = connected()
    const reply = vi.fn()
    h.session.manual({ Tap: { object: 3 } }, reply)
    h.deliver(unfinished)
    expect(reply).toHaveBeenCalledWith({ ok: false, reason: 'Taken back.' })
    expect(h.state().notice).toBeNull()
  })
})
