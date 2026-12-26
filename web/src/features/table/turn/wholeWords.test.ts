// Goal: a line that has too little room gives way to its short form, or loses whole words from its end and never ends on a word that leads on to one that is gone; the first form that fits is drawn.
import { renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { shorterForms, useWholeWords } from './wholeWords'

describe('the forms of a line', () => {
  it.each([
    ['Skipped Upkeep, Draw', ['Skipped 2 steps'], ['Skipped Upkeep, Draw', 'Skipped 2 steps']],
    ['Bo draws a card', undefined, ['Bo draws a card', 'Bo draws…', 'Bo…']],
    [
      'Bo casts Swords to Plowshares',
      undefined,
      ['Bo casts Swords to Plowshares', 'Bo casts Swords…', 'Bo casts…', 'Bo…'],
    ],
    ['Bo attacks Cy, Di', undefined, ['Bo attacks Cy, Di', 'Bo attacks Cy…', 'Bo attacks…', 'Bo…']],
    ['Upkeep', undefined, ['Upkeep']],
  ])('%s', (text, short, forms) => {
    expect(shorterForms(text, short)).toEqual(forms)
  })
})

describe('the form that is drawn', () => {
  const forms = shorterForms('Bo casts Swords to Plowshares')
  it.each([
    [40, 0],
    [16, 1],
    [9, 2],
    [2, 3],
  ])('in room for %i letters', (room, at) => {
    const drawn = { text: '' }
    const box = {
      clientWidth: room,
      get scrollWidth() {
        return drawn.text.length
      },
    } as HTMLElement
    const { result } = renderHook(() => (drawn.text = useWholeWords({ current: box }, forms)))
    expect(result.current).toBe(forms[at])
  })
})
