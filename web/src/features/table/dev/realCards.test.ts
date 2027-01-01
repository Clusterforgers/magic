// Goal: `/dev/table?cards=real` identifies the fixture's cards by the card fixtures' own ids at every number of seats, without a server (a double-faced card by its front), leaves tokens and abilities alone, and puts the showcase on the viewer's battlefield.
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import { buildFixture } from './fixture'
import { FRONT_OF, REAL_IDS, SHOWCASE_NAMES, withRealCards } from './realCards'

const CORPUS = path.resolve('../crates/mtg-cards/tests/fixtures/corpus')

/** The oracle id of the record of a card, or undefined where the corpus has none by that name. */
function recorded(name: string): string | undefined {
  const slug = name
    .normalize('NFD')
    .toLowerCase()
    .replace(/['’,.!]|\p{Mn}/gu, '')
    .replace(/[^a-z0-9]+/g, '_')
  const file = path.join(CORPUS, `${slug}.json`)
  if (!existsSync(file)) return undefined
  const card = JSON.parse(readFileSync(file, 'utf8')) as { name: string; oracle_id: string }
  return card.name.split(' // ')[0] === name ? card.oracle_id : undefined
}

describe('real cards for the dev table', () => {
  it.each([2, 4, 6])('knows every card of a table of %i that the corpus knows', (seats) => {
    const names = buildFixture({ seats }).view.objects.map((object) => FRONT_OF[object.name] ?? object.name)
    const known = [...new Set([...names, ...SHOWCASE_NAMES])].filter((name) => recorded(name) !== undefined)
    expect(known.length).toBeGreaterThan(10)
    for (const name of known) expect(REAL_IDS[name], name).toBe(recorded(name))
  })

  it('identifies the cards and adds the showcase to the battlefield', () => {
    const fixture = buildFixture({ seats: 2 })
    const name = fixture.view.objects[0]?.name ?? ''
    const real = withRealCards(fixture, { [name]: 'x', 'Jace Beleren': 'jace' }, 0)
    expect(
      real.view.objects.filter((object) => object.name === name).every((o) => o.identity?.oracle_id === 'x'),
    ).toBe(true)
    const added = real.view.objects.slice(fixture.view.objects.length)
    expect(added.map((object) => object.name)).toEqual([
      'Soldier',
      'Jace Beleren',
      'Insectile Aberration',
      'Grizzly Bears',
    ])
    expect(added.find((object) => object.kind === 'Token')?.identity).toBeUndefined()
    expect(real.view.battlefield.cards).toEqual(expect.arrayContaining(added.map((object) => object.id)))
  })
})
