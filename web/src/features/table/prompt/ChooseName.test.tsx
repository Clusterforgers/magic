/** Goal: the ChooseName prompt searches the whole catalog by what is typed (no list comes with the decision), offers at most eight names of cards of the kinds the source names (types it must have, types it must not have, none basic), one for each part of a card of two parts and judged by that part, answers with the name clicked, Enter takes the exact or only name, a name has to be given and what is typed is taken while the catalog cannot be searched, and a hand looked at before naming is offered by its names. */
import { screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { cardsApi } from '@/net/cards'
import type { CardHit, NameKinds, NameOptions } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, renderDecision } from '@/test-utils/combatTable'
import { nameable } from './kinds/ChooseName'
import { preloadRarePrompts } from './rarePrompts'

const source = must(creaturesOf(fixtureOf(2), 0)[0])

const hit = (name: string, type_line = 'Creature — Elf'): CardHit =>
  ({ oracle_id: `id-${name}`, name, type_line }) as unknown as CardHit

function mount(hits: CardHit[], given: Partial<NameOptions> = {}) {
  const search = vi
    .spyOn(cardsApi, 'search')
    .mockResolvedValue({ cards: hits, total: hits.length, page: 1, per_page: 24 })
  const table = renderDecision({ ChooseName: { source, text: 'Choose a card name.', ...given } })
  return { ...table, search }
}

afterEach(() => vi.restoreAllMocks())

beforeAll(preloadRarePrompts)

describe('the prompt', () => {
  it('searches what is typed and answers with the name of the hit clicked', async () => {
    const { user, answer, search } = mount([hit('Llanowar Elves'), hit('Elvish Mystic')])
    await user.type(screen.getByRole('searchbox'), 'elf')
    const button = await screen.findByRole('button', { name: 'Elvish Mystic' })
    expect(search).toHaveBeenLastCalledWith(expect.objectContaining({ text: 'elf' }), expect.anything())
    await user.click(button)
    expect(answer.mock.calls).toEqual([[{ ChooseName: 'Elvish Mystic' }]])
  })

  it('offers at most eight hits', async () => {
    const many = Array.from({ length: 20 }, (_, n) => hit(`Elf ${n}`))
    const { user } = mount(many)
    await user.type(screen.getByRole('searchbox'), 'elf')
    await screen.findByRole('button', { name: 'Elf 0' })
    expect(screen.getByRole('group', { name: 'Cards' }).querySelectorAll('button')).toHaveLength(8)
  })

  it('takes the only hit on Enter', async () => {
    const { user, answer } = mount([hit('Sol Ring', 'Artifact')])
    await user.type(screen.getByRole('searchbox'), 'sol')
    await screen.findByRole('button', { name: 'Sol Ring' })
    await user.keyboard('{Enter}')
    expect(answer.mock.calls).toEqual([[{ ChooseName: 'Sol Ring' }]])
  })

  it('shows the hand looked at before naming and names a card of it on a click', async () => {
    const { user, answer } = mount([], { looked: ['Sol Ring', 'Duress', 'Sol Ring'] })
    const seen = screen.getByRole('group', { name: 'Cards you looked at' })
    expect(seen.querySelectorAll('button')).toHaveLength(2)
    await user.click(within(seen).getByRole('button', { name: 'Duress' }))
    expect(answer.mock.calls).toEqual([[{ ChooseName: 'Duress' }]])
  })

  it('takes what is typed while the catalog cannot be searched, and never an empty name', async () => {
    const { user, answer, search } = mount([])
    expect(screen.queryByRole('button', { name: /^Name/ })).toBeNull()
    search.mockRejectedValue(new Error('offline'))
    await user.type(screen.getByRole('searchbox'), ' Sol Ring ')
    const button = await screen.findByRole('button', { name: 'Name what I typed' })
    await user.click(button)
    expect(answer.mock.calls).toEqual([[{ ChooseName: 'Sol Ring' }]])
    await user.clear(screen.getByRole('searchbox'))
    expect(button).toBeDisabled()
  })

  it('leaves lands out for a nonland name', async () => {
    const { user } = mount([hit('Forest', 'Basic Land — Forest'), hit('Llanowar Elves')], {
      kinds: { is: [], isnt: ['Land'], nonbasic: false },
    })
    await user.type(screen.getByRole('searchbox'), 'l')
    await screen.findByRole('button', { name: 'Llanowar Elves' })
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Forest' })).toBeNull())
  })
})

describe('nameable', () => {
  const kinds = {
    any: { is: [], isnt: [], nonbasic: false },
    nonland: { is: [], isnt: ['Land'], nonbasic: false },
    spell: { is: [], isnt: ['Creature', 'Land'], nonbasic: false },
    nonbasicLand: { is: ['Land'], isnt: [], nonbasic: true },
    notBasicLand: { is: [], isnt: [], nonbasic: true },
    creature: { is: ['Creature'], isnt: [], nonbasic: false },
    artifact: { is: ['Artifact'], isnt: [], nonbasic: false },
  } satisfies Record<string, NameKinds>

  it.each([
    ['Basic Land — Forest', 'any', true],
    ['Basic Land — Forest', 'nonland', false],
    ['Land Creature — Forest Dryad', 'nonland', false],
    ['Creature — Elf', 'nonland', true],
    ['Creature — Elf', 'spell', false],
    ['Artifact Creature — Golem', 'spell', false],
    ['Instant', 'spell', true],
    ['Land', 'nonbasicLand', true],
    ['Basic Snow Land — Forest', 'nonbasicLand', false],
    ['Artifact', 'nonbasicLand', false],
    ['Basic Land — Forest', 'notBasicLand', false],
    ['Land — Desert', 'notBasicLand', true],
    ['Creature — Elf', 'notBasicLand', true],
    ['Artifact Creature — Golem', 'creature', true],
    ['Instant', 'creature', false],
    ['Artifact Creature — Golem', 'artifact', true],
    ['Enchantment', 'artifact', false],
  ] as const)('"%s" for %s is %s', (type, kind, kept) => {
    expect(nameable([hit('X', type)], kinds[kind])).toHaveLength(kept ? 1 : 0)
  })

  it.each([
    ['any', '', ['Malakir Rebirth', 'Malakir Mire']],
    ['any', 'mire', ['Malakir Mire', 'Malakir Rebirth']],
    ['nonland', '', ['Malakir Rebirth']],
    ['nonbasicLand', '', ['Malakir Mire']],
    ['creature', '', []],
  ] as const)('names each part of a card for %s and "%s": %o', (kind, typed, names) => {
    const card = hit('Malakir Rebirth // Malakir Mire', 'Instant // Land')
    expect(nameable([card], kinds[kind], typed).map((named) => named.name)).toEqual(names)
  })
})
