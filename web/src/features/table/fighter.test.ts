// Goal: a creature of a joint attack or block is named by its controller only where that player shares the turn with the one who declares; in every other mode, and once it is gone or has changed hands, the declaring player stands.
import { describe, expect, it } from 'vitest'

import type { ObjectView, Teams } from '@/protocol/generated'
import { fighterOf } from './fighter'

const teams = (mode: string): Teams => ({ mode, seats: [0, 1, 0, 1] }) as unknown as Teams

describe('whose creature fights', () => {
  it.each<[string, Teams | null, number | undefined, number]>([
    ["the declaring player's own", teams('two_headed_giant'), 0, 0],
    ["a teammate's in Two-Headed Giant", teams('two_headed_giant'), 2, 2],
    ["a teammate's under shared turns", teams('shared_turns'), 2, 2],
    ["a teammate's where each takes a turn", teams('teams'), 2, 0],
    ['one an opponent has now', teams('two_headed_giant'), 1, 0],
    ['one that is gone', teams('two_headed_giant'), undefined, 0],
    ['one without teams', null, 2, 0],
  ])('%s', (_what, mode, controller, seat) => {
    const known = (): ObjectView | undefined =>
      controller === undefined ? undefined : ({ controller } as ObjectView)
    expect(fighterOf(mode, known)(7, 0)).toBe(seat)
  })
})
