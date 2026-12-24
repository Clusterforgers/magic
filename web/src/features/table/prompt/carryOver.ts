/**
 * Keeps the press that answered one question from answering the next: the second press of a double click on a target
 * must not land on the Confirm that takes its place and pay for the spell, nor that of the Confirm on the pass button (`docs/ui-design.md`, Flows of several steps).
 */
import { useEffect, useState } from 'react'
import type { MouseEvent } from 'react'

/** How long after an answer a final Confirm takes no press, in ms: the second press of a double click falls inside. */
export const CARRY_OVER = 300

/** When the seat of each session last answered. */
const answeredAt = new WeakMap<object, number>()

/** When the seat of each session last paid. */
const paidAt = new WeakMap<object, number>()

/** Notes that the seat of `session` answered a question now, a payment where `paid`. */
export function noteAnswer(session: object, paid = false): void {
  answeredAt.set(session, performance.now())
  if (paid) paidAt.set(session, performance.now())
}

/** Whether the seat of `session` paid a moment ago: the pass button that takes the place of its Confirm takes no press yet. */
export const justPaid = (session: object): boolean =>
  performance.now() - (paidAt.get(session) ?? Number.NEGATIVE_INFINITY) < CARRY_OVER

const left = (session: object): number =>
  (answeredAt.get(session) ?? Number.NEGATIVE_INFINITY) + CARRY_OVER - performance.now()

/** Whether a final Confirm that has just come still waits for the press before it to be over. */
export function useCarryOver(session: object): boolean {
  const [waiting, setWaiting] = useState(() => left(session) > 0)
  useEffect(() => {
    if (!waiting) return undefined
    const timer = setTimeout(() => setWaiting(false), Math.max(0, left(session)))
    return () => clearTimeout(timer)
  }, [waiting, session])
  return waiting
}

/** Whether `event` is the second or a later press of a multiple click, which began before what it lands on was there. */
export const isRepeatPress = (event: MouseEvent): boolean => event.detail > 1
