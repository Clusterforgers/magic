// Goal: the marks of the cards everybody has seen follow the server's counts, a count of 0 takes a mark back, and a deck list sent anew (a reconnect, another game) starts them from nothing.
import { describe, expect, it } from 'vitest'
import type { SeenCard, ServerMessage } from '@/protocol/generated'
import { priorityDecision, startSession } from '@/test-utils/harness'

const card = (seat: number, name: string, count: number): SeenCard => ({ seat, name, count })
const news = (...cards: SeenCard[]): ServerMessage => ({ type: 'CardsSeen', cards })
const LISTS: ServerMessage = { type: 'DeckPictures', cards: [] }

describe('the cards everybody has seen', () => {
  it.each<[string, ServerMessage[], SeenCard[]]>([
    ['nothing told', [LISTS], []],
    ['one told', [LISTS, news(card(1, 'Forest', 1))], [card(1, 'Forest', 1)]],
    [
      'a higher count',
      [LISTS, news(card(1, 'Forest', 1), card(0, 'Forest', 1)), news(card(1, 'Forest', 3))],
      [card(1, 'Forest', 3), card(0, 'Forest', 1)],
    ],
    ['taken back', [LISTS, news(card(1, 'Shock', 1)), news(card(1, 'Shock', 0))], []],
    [
      'told anew',
      [LISTS, news(card(1, 'Shock', 1)), LISTS, news(card(1, 'Forest', 2))],
      [card(1, 'Forest', 2)],
    ],
  ])('%s', (_, messages, marks) => {
    const h = startSession()
    h.join()
    h.deliver(priorityDecision(5), ...messages)
    expect(h.state().seenCards).toEqual(marks)
  })
})
