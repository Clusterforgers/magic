// Goal: a recorded game played into another page keeps every frame in its order and time, takes a question off the page when the recorded player answered it, and answers a preview by its decision and the answer it tries.
import { describe, expect, it } from 'vitest'
import { previewOf, script } from './frames.mjs'

const line = (t, way, message) => ({ t, way, text: JSON.stringify(message) })
const told = (frames) => script(frames).heard.map(({ t, text }) => [t, JSON.parse(text)])

describe('script', () => {
  it.each([
    ['Answer', 'a plain answer'],
    ['AnswerSame', 'an answer for all alike'],
  ])('ends the question at %s (%s)', (type) => {
    const question = { type: 'Decision', id: 4 }
    expect(
      told([
        line(1, 'in', question),
        line(5, 'out', { type, decision: 4 }),
        line(6, 'in', { type: 'Events' }),
      ]),
    ).toEqual([
      [1, question],
      [5, { ...question, deadline_ms: 1 }],
      [6, { type: 'Events' }],
    ])
  })

  it('sends on nothing the page said itself', () => {
    expect(told([line(1, 'out', { type: 'Join' }), line(2, 'out', { type: 'SetStop' })])).toEqual([])
  })

  it('answers a preview by its decision and the answer it tries', () => {
    const one = { type: 'Preview', decision: 7, answer: 'attack' }
    const other = { type: 'Preview', decision: 7, answer: 'stay' }
    const { heard, forecasts } = script([
      line(1, 'out', one),
      line(2, 'out', other),
      line(3, 'in', { type: 'Forecast', decision: 7, forecast: 'dies' }),
      line(4, 'in', { type: 'Forecast', decision: 7, forecast: 'lives' }),
    ])
    expect(heard).toEqual([])
    expect([one, other].map((asks) => JSON.parse(forecasts.get(previewOf(asks))).forecast)).toEqual([
      'dies',
      'lives',
    ])
    expect(forecasts.get(previewOf({ ...one, decision: 8 }))).toBeUndefined()
  })
})
