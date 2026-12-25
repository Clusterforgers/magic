// Goal: only running games and lobbies wait for a player, and the number kept for the next page is a whole number or 0, whatever the browser holds or refuses.
import { describe, expect, it } from 'vitest'
import type { KeyValueStore } from '@/lib/invites'
import type { MyGame } from '@/protocol/generated'
import { listed } from '@/test-utils/accountsServer'
import { openGames, rememberedOpenGames, rememberOpenGames } from './openGames'

const holding = (value: string | null): KeyValueStore => ({
  getItem: () => value,
  setItem: () => undefined,
})

describe('openGames', () => {
  it.each<[MyGame['status'], boolean]>([
    ['running', true],
    ['lobby', true],
    ['finished', false],
    ['failed', false],
  ])('%s: %s', (status, open) => {
    expect(openGames([listed({ status })])).toHaveLength(open ? 1 : 0)
  })
})

describe('the number kept', () => {
  it.each([
    [null, 0],
    ['2', 2],
    ['0', 0],
    ['-1', 0],
    ['1.5', 0],
    ['many', 0],
  ])('%j reads as %d', (value, count) => {
    expect(rememberedOpenGames(holding(value))).toBe(count)
  })

  it('is what was noted, and 0 in a browser that refuses', () => {
    rememberOpenGames(3)
    expect(rememberedOpenGames()).toBe(3)
    window.localStorage.clear()
    const refuses = (): never => {
      throw new Error('blocked')
    }
    const blocked = { getItem: refuses, setItem: refuses }
    rememberOpenGames(3, blocked)
    expect(rememberedOpenGames(blocked)).toBe(0)
  })
})
