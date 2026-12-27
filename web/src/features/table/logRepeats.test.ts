// Goal: what the log says over and over, one line twice in a row or a group of up to eight three times, is said once with its number on the lines that tell something, as a number of cards or tokens where the line counts them; anything in between, a line made by hand, a head and a step keep every line, and no line is lost or counted twice.
import { describe, expect, it } from 'vitest'
import type { FoldedLine } from './logFold'
import { foldRepeats } from './logRepeats'

const line = (text: string, more: Partial<FoldedLine> = {}): FoldedLine => ({
  seq: 0,
  text,
  minor: false,
  kind: 'play',
  passed: [],
  spoken: '',
  ...more,
})
const quiet = (text: string): FoldedLine => line(text, { minor: true })
const passes = line('All pass', { minor: true, passed: [0, 1] })
const times = <T>(count: number, group: readonly T[]): T[] =>
  Array.from({ length: count }, () => group).flat()
const texts = (lines: readonly FoldedLine[]): string[] => foldRepeats(lines).map(({ text }) => text)

describe('foldRepeats', () => {
  it.each([3, 9, 15])('says one line once for %i', (count) => {
    expect(texts(times(count, [line('You create a Goblin token')]))).toEqual([
      `You create ${count} Goblin tokens`,
    ])
  })

  it.each([
    ['Serra Angel deals 4 damage to you', 2, 'Serra Angel deals 4 damage to you (twice)'],
    ['Serra Angel deals 4 damage to you', 3, 'Serra Angel deals 4 damage to you (3 times)'],
    ['Cy draws a card', 2, 'Cy draws 2 cards'],
    ['You draw a card', 3, 'You draw 3 cards'],
    ['Bo creates an Angel token', 2, 'Bo creates 2 Angel tokens'],
    ['Bo creates a Zombie token, blocking Elf', 2, 'Bo creates a Zombie token, blocking Elf (twice)'],
  ])('says %j %i times as %j', (text, count, words) => {
    expect(texts(times(count, [line(text)]))).toEqual([words])
  })

  it.each([3, 15])('says a resolution once for %i', (count) => {
    const group = [
      passes,
      quiet('begins'),
      line('Bo loses 1 life'),
      line('You gain 1 life'),
      quiet('finishes'),
    ]
    expect(texts([line('Before'), ...times(count, group), line('After')])).toEqual([
      'Before',
      'All pass',
      'begins',
      `Bo loses 1 life (${count} times)`,
      `You gain 1 life (${count} times)`,
      'finishes',
      'After',
    ])
  })

  it('counts a quiet line that stands alone', () => {
    expect(texts(times(4, [quiet('Goblin becomes tapped')]))).toEqual(['Goblin becomes tapped (4 times)'])
  })

  it.each([
    ['two groups', times(2, [line('a'), line('b')])],
    ['something between', [line('a'), line('b'), line('a')]],
    ['lines made by hand', times(3, [line('a', { manual: true })])],
    ['steps', times(3, [line('Upkeep', { kind: 'step', minor: true })])],
    ['passes of other seats', [passes, line('All pass', { minor: true, passed: [1] }), passes]],
  ])('keeps every line of %s', (_, lines) => {
    expect(foldRepeats(lines)).toEqual(lines)
  })
})
