// Goal: what happened since the viewer last chose is kept whole however long the turn: it starts at the last question over an empty stack that has ended, outlives the log's limit and an answer over a spell, and follows a log that is made anew.
import { describe, expect, it } from 'vitest'
import { createStore } from 'zustand/vanilla'
import type { LogEntry, PlayState, PlayStore } from '@/play/store'
import { newsOf } from './news'

/** A play store of a log of lost life, one to a line, of which it keeps the newest `limit`. */
function game(limit = 500) {
  let seq = 0
  let id = 0
  let log: LogEntry[] = []
  const store = createStore(() => ({
    log,
    pending: null,
    view: { stack: { count: 0 } },
  })) as unknown as PlayStore
  const news = newsOf(store)
  const set = (state: object): void => store.setState(state as Partial<PlayState>)
  return {
    /** The life lost by the news. */
    lost: (): number => {
      const { after, log: lines } = news.getState()
      return lines.filter((line) => line.seq > after).length
    },
    loses(count: number, batch = 20) {
      for (let left = count; left > 0; left -= batch) {
        const more = Array.from({ length: Math.min(batch, left) }, (): LogEntry => ({
          seq: seq++,
          event: { Public: { LifeLost: { player: 0, amount: 1 } } },
        }))
        log = [...log, ...more].slice(-limit)
        set({ log })
      }
    },
    asks: (stack = 0) => set({ pending: { id: ++id }, view: { stack: { count: stack } } }),
    answers: () => set({ pending: null }),
    back(to: number) {
      seq = to + 1
      log = log.filter((line) => line.seq <= to)
      set({ log })
    },
  }
}

describe('the news of a game', () => {
  it.each([
    ['a short turn', 30],
    ['a turn longer than the log', 1300],
  ])('keeps %s whole', (_, count) => {
    const table = game()
    table.asks()
    table.answers()
    table.loses(count)
    table.asks()
    expect(table.lost()).toBe(count)
    table.answers()
    expect(table.lost()).toBe(0)
  })

  it.each([
    ['over a spell keeps it', 1, 7],
    ['over an empty stack ends it', 0, 2],
  ])('an answer %s', (_, stack, lost) => {
    const table = game()
    table.loses(5)
    table.asks(stack)
    table.answers()
    table.loses(2)
    expect(table.lost()).toBe(lost)
  })

  it('counts what comes with the end of the question', () => {
    const table = game()
    table.asks()
    table.loses(3)
    table.answers()
    expect(table.lost()).toBe(3)
  })

  it('forgets what a step taken back undid', () => {
    const table = game()
    table.asks()
    table.answers()
    table.loses(6)
    table.back(2)
    expect(table.lost()).toBe(3)
  })

  it.each<[string, object]>([
    ['a death by damage', { CreatureDied: { object: 7, cause: 'LethalDamage' } }],
    ['what moved', { ZoneChanged: { object: 7, from: 'Battlefield', to: { Graveyard: 0 } } }],
    ['damage', { DamageDealt: { source: 7, target: { Player: 0 }, amount: 2, form: 'Plain' } }],
  ])('keeps %s', (_, event) => {
    const store = createStore(() => ({ log: [], pending: null, view: { stack: { count: 0 } } }))
    const news = newsOf(store as unknown as PlayStore)
    const log = [{ seq: 0, event: { Public: event } }]
    ;(store as unknown as PlayStore).setState({ log } as unknown as Partial<PlayState>)
    expect(news.getState().log).toEqual(log)
  })
})
