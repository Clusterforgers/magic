// Goal: a step's line reads as the press, the text, the paste or the repeat it names, and a version gets the ways its commits have.
import { expect, test } from 'vitest'
import { stepOf, waysOf } from './play.mjs'

test.each([
  ['button Confirm*', { target: 'button Confirm*' }],
  ['card Hill Giant @1 #2', { target: 'card Hill Giant @1 #2' }],
  ['field Name = Ada', { target: 'field Name', text: 'Ada' }],
  ['css main input = a = b', { target: 'css main input', text: 'a = b' }],
  ['css #list << 4 Shock|20 Mountain', { target: 'css #list', paste: '4 Shock\n20 Mountain' }],
  ['pick Elf until button Confirm*', { target: 'pick Elf', until: 'button Confirm*' }],
  ['rest hand Shock', { target: 'hand Shock', how: 'rest' }],
  ['hold card Hill Giant @1', { target: 'card Hill Giant @1', how: 'hold' }],
  ['right pick Shock', { target: 'pick Shock', how: 'right' }],
  ['wheel hand Shock', { target: 'hand Shock', how: 'wheel' }],
  ['owed button Confirm payment', { target: 'button Confirm payment' }],
])('%s', (line, step) => {
  expect(stepOf(line)).toEqual(step)
})

test.each([
  ['before the change', [], ['old']],
  ['after the change', ['c1'], ['new']],
  ['with a second way beside it', ['c1', 'c2'], ['new', 'quick']],
])('a version %s', (_, commits, names) => {
  const flow = {
    ways: [
      { name: 'old', until: 'c1' },
      { name: 'new', since: 'c1' },
      { name: 'quick', since: 'c2' },
    ],
  }
  expect(waysOf(flow, (commit) => commits.includes(commit)).map((way) => way.name)).toEqual(names)
})

test('a flow with one path has it on every version', () => {
  const ways = waysOf({ steps: ['pass'], touch: ['button Go'] }, () => false)
  expect(ways).toEqual([{ name: 'path', steps: ['pass'], touch: ['button Go'] }])
})
