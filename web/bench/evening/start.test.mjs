// Goal: a staged game has begun as soon as any seat is asked, also when the person is not the first; a refusal ends the start with the server's words.
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { lateTable } from './lateTables.mjs'
import { start } from './start.mjs'

const SERVERS = { server: 'http://server', orders: 'http://orders', web: 'http://web', protocol: 1 }
let answer

/** A server that says `answer` to a seat that is ready. */
class Socket extends EventTarget {
  constructor() {
    super()
    queueMicrotask(() => this.dispatchEvent(new Event('open')))
  }
  send(text) {
    if (JSON.parse(text).type !== 'Ready') return
    const event = Object.assign(new Event('message'), { data: JSON.stringify(answer) })
    queueMicrotask(() => this.dispatchEvent(event))
  }
  close() {}
}

beforeEach(() => {
  vi.stubGlobal('WebSocket', Socket)
  vi.stubGlobal('fetch', async () => ({ ok: true, json: async () => ({ game: 'g1', tokens: ['t1'] }) }))
})
afterEach(() => vi.unstubAllGlobals())

it.each([
  ['the own seat is asked', { type: 'Decision', id: 1, decision: { player: 0, kind: 'Mulligan' } }],
  ['another seat is asked', { type: 'Deciding', seats: [{ seat: 2, kind: 'ChooseTargets' }] }],
])('a game has begun when %s', async (_words, said) => {
  answer = said
  const table = lateTable({ kind: 'commander', from: 0 })
  await expect(start(SERVERS, 'one', table)).resolves.toBe('http://web/game/g1#seat=0&token=t1')
})

it('a refusal is told with its reason', async () => {
  answer = { type: 'Error', code: 'Internal', message: 'the game could not be started' }
  const table = lateTable({ kind: 'commander', from: 0 })
  await expect(start(SERVERS, 'one', table)).rejects.toThrow('one was refused: the game could not be started')
})
