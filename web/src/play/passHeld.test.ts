// Goal: the session keeps the server's word that the table holds this seat's pass, asks for it back with one flat message, forgets it on a new Welcome, and shows the question the seat is asked again as any other.
import { describe, expect, it } from 'vitest'
import type { Answer } from '@/protocol/generated'
import { priorityDecision, startSession } from '@/test-utils/harness'

const PASS: Answer = { Priority: 'Pass' }

describe('a pass the table holds', () => {
  it.each([2, 4])('is held, taken back and asked again at %i seats', (seats) => {
    const h = startSession()
    h.join(0, seats)
    h.deliver(priorityDecision(7))
    expect(h.session.answer(PASS)).toBe(true)
    h.deliver({ type: 'PassHeld', held: true })
    expect(h.state().passHeld).toBe(true)
    expect(h.session.takeBackPass()).toBe(true)
    expect(h.sentOf('TakeBackPass')).toEqual([{ type: 'TakeBackPass' }])
    h.deliver(priorityDecision(8))
    h.deliver({ type: 'PassHeld', held: false })
    expect(h.state()).toMatchObject({ passHeld: false, pending: { id: 8 }, answered: null })
  })

  it('is forgotten on a new Welcome', () => {
    const h = startSession()
    h.join(0, 4)
    h.deliver({ type: 'PassHeld', held: true })
    h.join(0, 4)
    expect(h.state().passHeld).toBe(false)
  })
})
