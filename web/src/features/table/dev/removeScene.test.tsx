/** Goal: `?prompt=counters|counters-one|counters-ten` hand the viewer, at every seat count, a decision the wire parser accepts whose rows are counters the viewer's own creatures hold on the table, more of them than go. */
import { describe, expect, it } from 'vitest'
import { parseMessage } from '@/net/parse'
import { must } from '@/test-utils/batches'
import { fixtureGame } from './devGame'
import { REMOVE_PROMPTS } from './removeScene'

describe.each(Object.keys(REMOVE_PROMPTS))('?prompt=%s', (prompt) => {
  it.each([2, 4, 12])('asks for counters that are there at %i seats', (seats) => {
    const { pending, view } = fixtureGame({ seats, prompt }).session.store.getState()
    const { decision, id } = must(pending)
    expect(parseMessage({ type: 'Decision', id, decision }).ok).toBe(true)
    if (!('RemoveCounters' in decision.kind)) throw new Error('another question')
    const { from, total } = decision.kind.RemoveCounters
    for (const row of from) {
      const held = must(must(view).objects.find((object) => object.id === row.on))
      expect(held.controller).toBe(decision.player)
      expect(held.counters).toContainEqual([row.counter, row.count])
    }
    expect(from.reduce((all, row) => all + row.count, 0)).toBeGreaterThan(total)
  })
})
