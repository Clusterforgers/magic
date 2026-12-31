// Goal: an evening's pictures carry what was asked and what happened before them, a walk leaves out the bare passes nobody looks at, and an event reads with the names of its cards and seats or not at all.
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import { walkBrief, walkOf } from './moments.mjs'
import { GAMES } from './decks.mjs'
import { tell } from './told.mjs'

const game = GAMES.find(({ id }) => id === 'duel-1400')

/** Records `lines` as the game and walks through it. */
function walked(lines, count = 20, from = 0) {
  const dir = mkdtempSync(path.join(tmpdir(), 'walk-'))
  mkdirSync(path.join(dir, game.id))
  const text = lines.map((line) => JSON.stringify(line)).join('\n')
  writeFileSync(path.join(dir, game.id, 'record.jsonl'), text)
  return walkOf(dir, game, count, from)
}
const at = { active: 0, step: 'Main1', stack: 0 }
const events = (...told) => ({ what: 'events', ...at, events: told, told })
const asked = (id, kind) => ({ what: 'asked', id, kind, ...at, text: 'Which?', answers: 2 })
const answered = (id, kind, said) => ({ what: 'answered', id, kind, said })
const picture = (name) => ({ what: 'picture', name })

describe('a walk', () => {
  it('names the question that stands, also when it came before the note of the last answer', () => {
    const [one, two] = walked([
      events('SpellCast'),
      asked(1, 'Priority'),
      picture('1.jpg'),
      asked(2, 'ChooseMode'),
      answered(1, 'Priority', 'cast Bolt'),
      picture('2.jpg'),
    ])
    expect([one.asked, one.did, one.told]).toEqual(['Priority', 'cast Bolt', ['SpellCast']])
    expect([two.asked, two.told, two.question.text]).toEqual(['ChooseMode', [], 'Which?'])
  })

  it('leaves out a pass like the one before it', () => {
    const passes = [1, 2, 3].flatMap((id) => [
      asked(id, 'Priority'),
      picture(`${id}.jpg`),
      answered(id, 'Priority', 'pass'),
    ])
    expect(walked([events('LandPlayed'), ...passes])).toHaveLength(1)
  })

  it.each([
    [2, 0, ['0', '1']],
    [2, 0.5, ['2', '3']],
    [2, 0.9, ['2', '3']],
    [9, 0.5, ['0', '1', '2', '3']],
  ])('%i pictures from %f of the game', (count, from, names) => {
    const lines = [0, 1, 2, 3].flatMap((index) => [events(`e${index}`), picture(`${index}.jpg`)])
    expect(walked(lines, count, from).map(({ file }) => path.basename(file, '.jpg'))).toEqual(names)
  })

  it.each(GAMES.filter(({ kind }) => kind !== undefined))('$id tells who sits there', (one) => {
    expect(walkBrief(one)).toContain('is called Ana')
  })
})

describe('an event in words', () => {
  const seen = { objects: new Map([[70, { name: 'Shock' }]]), names: ['Ana', 'Bo'] }
  it.each([
    [{ Public: { SpellCast: { player: 1, object: 70 } } }, ['SpellCast player=Bo object=Shock']],
    [{ Public: { CreatureDied: { object: 71 } } }, ['CreatureDied object=Bear']],
    [{ Public: { CreatureDied: { object: 72 } } }, ['CreatureDied object=#72']],
    [{ Public: { PriorityGranted: { player: 1 } } }, []],
    [{ Public: 'DamageCleared' }, []],
  ])('%j', (event, words) => {
    expect(tell(event, seen, new Map([[71, { name: 'Bear' }]]))).toEqual(words)
  })
})
