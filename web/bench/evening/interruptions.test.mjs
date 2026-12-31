// Goal: a record tells every interruption once: a stop by whose turn, step and object it is, a question by its kind, each with its presses and seconds until the answer; a notice counts only while it covers buttons of an open question; a wait, a move or a scroll counts only when it is felt and no press made it; what follows the end of the game does not count.
import { describe, expect, it } from 'vitest'
import { interruptions, stopOf, table } from './interruptions.mjs'

const asked = (t, id, kind = 'Priority', at = {}) => ({
  what: 'asked',
  t,
  id,
  kind,
  turn: 1,
  active: 0,
  step: 'Main1',
  stack: 0,
  ...at,
})
const sent = (t) => ({ what: 'sent', t, type: 'AnswerDecision' })
const events = (t, turn = 1) => ({ what: 'events', t, turn, events: [] })
const screen = (t, key, is, more = {}) => ({ what: 'screen', t, key, is, sincePress: 5000, ...more })
const told = (lines) => interruptions(lines).map(({ kind, ms }) => [kind, ms])

describe('a stop', () => {
  it.each([
    [{ step: 'Main1', stack: 0 }, true, 'stop: your first main phase'],
    [{ step: 'Main2', stack: 0 }, true, 'stop: your second main phase'],
    [{ step: 'DeclareBlockers', stack: 0 }, true, 'stop: your combat'],
    [{ step: 'DeclareAttackers', stack: 0 }, false, "stop: another's combat"],
    [{ step: 'End', stack: 0 }, false, "stop: another step of another's turn"],
    [{ step: 'End', stack: 0 }, true, 'stop: another step of yours'],
    [{ step: 'Main1', stack: 2, top: { seat: 0 } }, true, 'stop: your own on the stack'],
    [{ step: 'Main1', stack: 1, top: { seat: 2 } }, true, "stop: another's on the stack"],
  ])('%j on the own turn: %s is "%s"', (asked, own, kind) => {
    expect(stopOf(asked, own)).toBe(kind)
  })

  it('lasts until its answer and holds the presses of it', () => {
    const [one] = interruptions([
      asked(1000, 7),
      sent(2200),
      { what: 'answered', t: 2300, id: 7, said: 'pass', presses: ['a', 'b'] },
    ])
    expect([one.kind, one.ms, one.presses]).toEqual(['stop: your first main phase', 1200, 2])
  })
})

describe('what else holds a player up', () => {
  it.each([
    [
      'a notice over a question, from the question on',
      [screen(500, 'notices', 'moment over 3'), asked(1000, 1, 'YesNo'), screen(3000, 'notices', '')],
      ['covers a question: moment', 2000],
    ],
    [
      'a notice that goes with the answer',
      [asked(1000, 1, 'YesNo'), screen(1500, 'notices', 'moment over 3'), sent(1800)],
      ['covers a question: moment', 300],
    ],
    ['a late answer of the table', [sent(1000), events(1900)], ['wait: the table answers a press', 900]],
    [
      'the turn of the others',
      [sent(1000), events(1100), asked(4000, 2, 'YesNo')],
      ['wait: the others play', 3000],
    ],
    ['a part that moves', [screen(1, 'moved', 'tabs-content | hand-fan')], ['the page moves by itself', 0]],
    ['a list that scrolls', [screen(1, 'scrolled', 'tile-strip')], ['a list scrolls by itself', 0]],
    [
      'the focus',
      [screen(1, 'focus', 'button Pass', { was: 'button Forest' })],
      ['focus moves by itself', 0],
    ],
  ])('counts %s', (_, lines, one) => {
    expect(told(lines)).toContainEqual(one)
  })

  it.each([
    ['a notice with no question', [screen(1, 'notices', 'moment over 3'), screen(900, 'notices', '')]],
    [
      'a notice over no button',
      [asked(1, 1), screen(2, 'notices', 'moment over 0'), screen(900, 'notices', '')],
    ],
    [
      'the window of the question',
      [asked(1, 1), screen(2, 'notices', 'choice-overlay over 9'), screen(900, 'notices', '')],
    ],
    ['a quick answer of the table', [sent(1000), events(1100)]],
    ['what a press moved', [screen(1, 'moved', 'hand-fan', { sincePress: 100 })]],
    ['the log that follows its newest line', [screen(1, 'scrolled', ''), screen(2, 'moved', 'tabs-content')]],
    ['the screen after the end', [screen(1, 'over', 'You won'), screen(2, 'moved', 'hand-fan')]],
  ])('leaves out %s', (_, lines) => {
    expect(told(lines).filter(([kind]) => !kind.startsWith('stop'))).toEqual([])
  })
})

it('a table holds each kind once, by what it costs, for a hundred turns', () => {
  const found = [
    { kind: 'a', ms: 1000, presses: 1 },
    { kind: 'b', ms: 5000, presses: 0 },
    { kind: 'a', ms: 2000, presses: 1 },
  ]
  const rows = table([
    { turns: 10, found },
    { turns: 10, found },
  ])
    .split('\n')
    .slice(2)
  expect(rows).toEqual([
    '| b | 10.0 (10.0..10.0) | 0.0 (0.0..0.0) | 50.0 (50.0..50.0) | 5.0 |',
    '| a | 20.0 (20.0..20.0) | 20.0 (20.0..20.0) | 30.0 (30.0..30.0) | 2.0 |',
  ])
})
