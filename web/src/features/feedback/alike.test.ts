// Goal: what somebody writes finds the planned titles about the same thing, whatever the endings and the order of the
// words, the closest first; words of every second sentence find nothing, and most texts are offered nothing.
import { describe, expect, it } from 'vitest'
import type { PlannedFeedback } from '@/protocol/generated'
import { alike, wordsOf } from './alike'

const plan = (title: string): PlannedFeedback => ({ id: title, title, kind: 'idea', mine: false })
const PLANNED = [
  'Undo for a tapped land',
  'A sound when your turn starts',
  'Sort decks by colour',
  'Larger text in the log',
  'Larger text on phones',
  'Spectators see the timer',
  'Emotes',
].map(plan)
const titles = (text: string): string[] => alike(text, PLANNED).map(({ title }) => title)

describe('planned titles that look alike', () => {
  it.each([
    ['i want to undo tapping a land', 'Undo for a tapped land'],
    ['LANDS: cannot UNDO', 'Undo for a tapped land'],
    ['please play sounds as a turn starts', 'A sound when your turn starts'],
    ['sorting my deck list', 'Sort decks by colour'],
    ['the log has tiny text', 'Larger text in the log'],
    ['the text is tiny on my phone', 'Larger text on phones'],
    ['I would love an emote', 'Emotes'],
  ])('"%s" finds "%s" first', (text, title) => {
    expect(titles(text)[0]).toBe(title)
  })

  it.each([
    ['nothing written', ''],
    ['only common words', 'the game does not work when I play a card'],
    ['one shared word of several', 'the land was destroyed twice'],
    ['another matter', 'My commander tax is too high'],
    ['another script', 'カードが動かない'],
  ])('%s finds nothing', (_why, text) => {
    expect(titles(text)).toEqual([])
  })

  it('offers three at most', () => {
    const many = Array.from({ length: 9 }, (_, at) => ({ ...plan('Larger text'), id: String(at) }))
    expect(alike('larger text', many)).toHaveLength(3)
  })

  it('reads one word in all its endings', () => {
    for (const forms of [
      'tap taps tapped tapping',
      'sort sorts sorted sorting',
      'timer timers',
      'phone phones',
    ])
      expect(wordsOf(forms).size, forms).toBe(1)
  })
})
