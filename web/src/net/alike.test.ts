/** Goal: objects alike arrive once and are written out where a frame, a snapshot or a replay is read, with every other field shared; one that names no earlier object is refused, and the cards a move showed reach the log. */
import { describe, expect, it } from 'vitest'
import { isRecord } from './check'
import { withWholeObjects, wholeObjects } from './alike'
import { parseMessage } from './parse'
import { lateJoin } from '@/test-utils/transcripts'

const goblin = { id: 4, name: 'Goblin', types: ['Creature'], permanent: { tapped: false } }

describe('objects alike', () => {
  it.each([
    ['one that is like the first', [goblin, { id: 5, like: 4 }], [goblin, { ...goblin, id: 5 }]],
    [
      'one that is like one of those alike',
      [goblin, { id: 5, like: 4 }, { id: 9, like: 5 }],
      [goblin, { ...goblin, id: 5 }, { ...goblin, id: 9 }],
    ],
    ['one that names nothing before it', [{ id: 5, like: 4 }, goblin], [{ id: 5, like: 4 }, goblin]],
    ['none alike', [goblin], [goblin]],
    ['no list', 'x', 'x'],
  ])('writes out %s', (_what, sent, whole) => {
    expect(wholeObjects(sent)).toEqual(whole)
  })

  it('shares what those alike have, so nothing is drawn twice for them', () => {
    const [first, second] = wholeObjects([goblin, { id: 5, like: 4 }]) as (typeof goblin)[]
    expect(second?.types).toBe(first?.types)
    expect(second?.permanent).toBe(first?.permanent)
  })

  it('leaves what holds no objects as it is', () => {
    expect(withWholeObjects({ table: 1 })).toEqual({ table: 1 })
    expect(withWholeObjects(null)).toBeNull()
  })

  it.each(['Events', 'Snapshot'])('reads a frame of %s with objects alike', (type) => {
    const frame = lateJoin.raw.find((item) => {
      if (!isRecord(item) || item.type !== type) return false
      const holder = type === 'Events' ? item : item.state
      return isRecord(holder) && Array.isArray(holder.objects) && holder.objects.length > 0
    })
    if (!isRecord(frame)) throw new Error(`no ${type} in the fixture`)
    const holder = (type === 'Events' ? frame : frame.state) as { objects: { id: number }[] }
    const [first] = holder.objects
    const send = (more: unknown[]): unknown => {
      const held = { ...holder, objects: [first, ...more] }
      return type === 'Events' ? { ...frame, ...held } : { ...frame, state: held }
    }
    const read = parseMessage(send([{ id: 9001, like: first?.id }]))
    expect(read).toEqual({
      ok: true,
      message: expect.objectContaining(
        type === 'Events'
          ? { objects: [first, { ...first, id: 9001 }] }
          : { state: expect.objectContaining({ objects: [first, { ...first, id: 9001 }] }) },
      ),
    })
    expect(parseMessage(send([{ id: 9001, like: 9000 }])).ok).toBe(false)
  })

  it('keeps the cards a move showed that are no objects of the board, for the log to name', () => {
    const frame = lateJoin.raw.find((item) => isRecord(item) && item.type === 'Events')
    if (!isRecord(frame)) throw new Error('no Events in the fixture')
    const card = (frame.objects as { id: number }[] | undefined)?.[0] ?? { id: 9001 }
    const read = parseMessage({ ...frame, shown: [card] })
    expect(read).toEqual({ ok: true, message: expect.objectContaining({ shown: [card] }) })
    const bare = parseMessage(frame)
    expect(bare.ok && Object.keys(bare.message)).not.toContain('shown')
  })
})
