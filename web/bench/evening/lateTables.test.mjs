// Goal: each late table seats a person and three bots with 33 permanents each whose cards all have a record, the same at every call, and one of them makes tokens of many kinds.
import { expect, it } from 'vitest'
import { record } from '../lib/table.mjs'
import { LATE, lateTable } from './lateTables.mjs'

it.each(LATE.map(({ id, ...game }) => [id, game]))('%s is dealt whole', (_id, game) => {
  const { seats, format } = lateTable(game)
  expect(format).toBe('commander')
  expect(seats.map(({ bot }) => bot ?? 'person')).toEqual(['person', 'normal', 'normal', 'normal'])
  for (const { battlefield, hand, library, commanders } of seats) {
    expect(battlefield).toHaveLength(33)
    expect(hand).toHaveLength(5)
    for (const name of [...battlefield, ...hand, ...library, ...commanders])
      expect(() => record(name)).not.toThrow()
  }
  expect(lateTable(game)).toEqual(lateTable(game))
})

it('holds a table of decks that make tokens', () => {
  const { seats } = lateTable(LATE.find(({ id }) => id === 'tokens'))
  const makes = (name) => /create[^.]*token/iu.test(record(name).oracle_text ?? '')
  const kinds = new Set(seats.flatMap(({ battlefield }) => battlefield.filter(makes)))
  expect(kinds.size).toBeGreaterThan(8)
})
