// Goal: terms typed into the search become the parameters of the card search in every spelling a player knows, a half-typed term asks nothing, words of card names that look like terms stay names, a wrong term says why and is left out, what was read is told in words, and a corrected name keeps the terms around it.
import { describe, expect, it } from 'vitest'
import { NO_FILTERS, queryOf } from './search'
import { readTerms, withText } from './terms'

const read = (typed: string) => {
  const { said: _, problems: __, ...terms } = readTerms(typed)
  return terms
}

describe('a term', () => {
  it.each([
    ['t:elf', { type: 'elf' }],
    ['type:elf t:warrior', { type: 'elf warrior' }],
    ['t:"legendary creature"', { type: 'legendary creature' }],
    ['T:Elf', { type: 'Elf' }],
    ['c:green', { colors: 'G', colorsMatch: 'includes' }],
    ['c:gu', { colors: 'UG', colorsMatch: 'includes' }],
    ['color=UR', { colors: 'UR', colorsMatch: 'exactly' }],
    ['c<=wub', { colors: 'WUB', colorsMatch: 'within' }],
    ['c:colorless', { colors: 'C', colorsMatch: 'includes' }],
    ['id:bg', { identity: 'BG' }],
    ['mv:3', { manaValue: '3' }],
    ['cost=3', { manaValue: '3' }],
    ['cmc<=2', { manaValue: '0-2' }],
    ['mv<2', { manaValue: '0-1' }],
    ['mv>=5', { manaValue: '5+' }],
    ['mv>5', { manaValue: '6+' }],
    ['mv:5+', { manaValue: '5+' }],
    ['mv:2-4', { manaValue: '2-4' }],
    ['mv>=2 mv<=4', { manaValue: '2-4' }],
    ['f:modern', { format: 'modern' }],
    ['format:comm', { format: 'commander' }],
    ['o:draw', { text: 'draw' }],
    ['o:"draw a card"', { text: '"draw a card"' }],
  ])('%s', (typed, terms) => {
    expect(read(typed)).toEqual({ text: '', ...terms })
    expect(readTerms(typed).problems).toEqual([])
  })

  it.each(['t:', 'elf t:', 'c: elf', 'mv>='])('%j asks nothing before it has a value', (typed) => {
    expect(read(typed)).toEqual({ text: typed.includes('elf') ? 'elf' : '' })
  })

  it.each([
    'Circle of Protection: Red',
    'Ratonhnhake:ton',
    '"exact phrase" -flying',
    'draw or discard',
    '1:1',
  ])('%j stays a name or rules text', (typed) => {
    expect(read(typed)).toEqual({ text: typed })
  })

  it.each([
    ['c:teal', /no color/],
    ['id:xy', /no color/],
    ['mv:x', /no mana value/],
    ['mv>=2-4', /no mana value/],
    ['f:p', /no format/],
    ['pow:3', /no term “pow”/],
    ['-t:elf', /cannot be left out/],
    ['mv>5 mv<3', /fits all/],
  ])('%s says what is wrong and is left out', (typed, problem) => {
    expect(readTerms(`bolt ${typed}`).problems).toEqual([expect.stringMatching(problem)])
    expect(read(`bolt ${typed}`)).toEqual({ text: 'bolt' })
  })
})

it.each([
  ['t:elf c:green mv<=3', 'type elf · green · mana value 3 or less'],
  ['c:wu', 'both white and blue'],
  ['c:wub', 'all of white, blue and black'],
  ['c<=wu', 'only white or blue'],
  ['id:bg f:modern', 'for a black-green deck · legal in Modern'],
  ['mv>=5', 'mana value 5 or more'],
])('%s is told as "%s"', (typed, said) => {
  expect(readTerms(typed).said.join(' · ')).toBe(said)
})

it('wins over the filter of its kind, and types of both count', () => {
  const filters = { ...NO_FILTERS, identity: ['R'], type: 'elf', manaValue: '7', format: 'legacy' }
  expect(queryOf({ ...filters, text: 'bolt' })).toEqual({
    text: 'bolt',
    identity: 'R',
    type: 'elf',
    manaValue: '7',
    format: 'legacy',
    page: 1,
  })
  expect(queryOf({ ...filters, text: 'id:g t:warrior mv:2 f:modern' })).toEqual({
    text: '',
    identity: 'G',
    type: 'warrior elf',
    manaValue: '2',
    format: 'modern',
    page: 1,
  })
  expect(queryOf({ ...NO_FILTERS, text: 't:' })).toBeNull()
})

it('keeps its place when the name beside it is corrected', () => {
  expect(withText('lightening c:red bolt mv:1', 'Lightning Bolt')).toBe('Lightning Bolt c:red mv:1')
  expect(withText('o:lightening', 'Lightning Bolt')).toBe('Lightning Bolt')
})
