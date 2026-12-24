// Goal: what a resolved ability leaves on a card reads the same for every kind of state and every viewer (its controller, its owner, another player, a spectator): each value that can be chosen, the cards held in exile, who may play a card and until whose turn, whose a stolen card is, what a waiting trigger does and what the card may not do or gained; an ordinary card says nothing, a secret choice says only that there is one, what matters most comes first, and two permanents with different marks never share a pile.
import { describe, expect, it } from 'vitest'
import type { Chosen, LastingView, ModifierView, ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { card } from '@/test-utils/cards'
import { doingKey, doingOf, durationWords, effectParts, fitDoings } from './doing'
import type { Doing, DoingContext } from './doing'
import { groupPermanents } from './group'

const NAMES = ['Ana', 'Bo', 'Cy', 'Di']
const CARDS: Readonly<Record<number, string>> = { 50: 'Serra Angel', 51: 'Counterspell', 52: '' }

const at = (viewer: number | null, waits: readonly LastingView[] = []): DoingContext => ({
  name: (seat) => must(NAMES[seat]),
  viewer,
  card: (id) => (CARDS[id] === undefined ? undefined : { name: CARDS[id] }),
  waits,
})

const object = (over: Partial<ObjectView> = {}): ObjectView => ({
  ...card({ id: 1 }),
  owner: 0,
  controller: 0,
  ...over,
})
const change = (effect: string, over: Partial<ModifierView> = {}): ModifierView => ({
  effect,
  source: 'Source',
  count: 1,
  ...over,
})
const only = (doings: readonly Doing[]): Doing => {
  expect(doings).toHaveLength(1)
  return must(doings[0])
}

describe('doingOf', () => {
  it.each([0, 1, null])('says nothing of an ordinary card (viewer %s)', (viewer) => {
    expect(doingOf(object(), at(viewer))).toEqual([])
    expect(doingOf(object({ modifiers: [change('+2/+2')] }), at(viewer))).toEqual([])
  })

  it.each<[Chosen, string, string]>([
    [{ Color: 'Blue' }, 'Blue', 'Chosen color: Blue'],
    [{ Colors: ['Blue', 'Red'] }, 'Blue and Red', 'Chosen colors: Blue and Red'],
    [{ CreatureType: 'Elf' }, 'Elf', 'Chosen creature type: Elf'],
    [{ LandType: 'Island' }, 'Island', 'Chosen land type: Island'],
    [{ CardType: 'Artifact' }, 'Artifact', 'Chosen card type: Artifact'],
    [{ Name: 'Arcbound Ravager' }, 'Arcbound Ravager', 'Chosen card name: Arcbound Ravager'],
    [{ Number: 3 }, '3', 'Chosen number: 3'],
    [{ Word: 'Khans' }, 'Khans', 'Chosen option: Khans'],
    [{ Player: 1 }, 'Bo', 'Chosen player: Bo'],
    [{ Player: 0 }, 'You', 'Chosen player: You'],
    [{ Players: [1, 2] }, 'Bo and Cy', 'Chosen players: Bo and Cy'],
  ])('names the chosen value %j', (chosen, label, words) => {
    expect(only(doingOf(object({ chosen }), at(0)))).toMatchObject({ kind: 'chosen', label, words })
  })

  it.each([0, 1, null])('says what a copy was printed as, where that is known (viewer %s)', (viewer) => {
    const copy = (over: Partial<NonNullable<ObjectView['copy']>>) => object({ copy: { of: 50, ...over } })
    expect(only(doingOf(copy({ printed: 'Clone' }), at(viewer)))).toMatchObject({
      kind: 'copy',
      label: 'Was Clone',
    })
    expect(doingOf(copy({}), at(viewer))).toEqual([])
  })

  it('says of a secret choice only that there is one, but its maker reads it', () => {
    const others = only(doingOf(object({ chosen_secretly: true }), at(1)))
    expect(others).toMatchObject({ label: 'Secret', words: 'Ana made a secret choice for it' })
    const own = only(doingOf(object({ chosen: { Name: 'Shock' }, chosen_secretly: true }), at(0)))
    expect(own.words).toBe('Chosen card name: Shock. Only you see it')
  })

  it.each<[number[], string, string]>([
    [[50], 'Serra Angel', 'Exiled with it: Serra Angel'],
    [[52], '1 card', 'Exiled with it: a face-down card'],
    [[50, 51], '2 cards', 'Exiled with it: Serra Angel and Counterspell'],
  ])('names the cards %j a permanent holds', (ids, label, words) => {
    expect(only(doingOf(object({ exiled_with: ids }), at(null)))).toMatchObject({
      kind: 'holds',
      label,
      words,
      ids,
    })
  })

  it.each<[number | null, string, string, boolean]>([
    [0, 'Yours', 'Your card, controlled by Bo (Control Magic)', false],
    [1, "Ana's", "Ana's card, controlled by you (Control Magic)", false],
    [null, "Ana's", "Ana's card, controlled by Bo (Control Magic)", false],
    [0, 'Back to you', 'Your card, controlled by Bo until end of turn (Threaten)', true],
    [1, 'Back to Ana', "Ana's card, controlled by you until end of turn (Threaten)", true],
    [2, 'Back to Ana', "Ana's card, controlled by Bo until end of turn (Threaten)", true],
  ])('says to viewer %s whose a stolen card is', (viewer, label, words, soon) => {
    const by = change('Control changed', {
      source: soon ? 'Threaten' : 'Control Magic',
      ...(soon ? { duration: 'until end of turn' } : {}),
    })
    const stolen = object({ zone: 'Battlefield', owner: 0, controller: 1, modifiers: [by] })
    const mark = only(doingOf(stolen, at(viewer)))
    expect(mark).toMatchObject({ kind: 'owner', label, words, seat: 0 })
    expect(mark.soon === true).toBe(soon)
  })

  it.each<[number | null, string, string]>([
    [0, 'You may play', 'You may play it until the end of your next turn (Light Up the Stage)'],
    [1, 'Ana may play', "Ana may play it until the end of Ana's next turn (Light Up the Stage)"],
    [null, 'Ana may play', "Ana may play it until the end of Ana's next turn (Light Up the Stage)"],
  ])('says to viewer %s who may play an exiled card', (viewer, label, words) => {
    const exiled = object({
      zone: 'Exile',
      playable: [
        { player: 0, source: 'Light Up the Stage', duration: 'until the end of your next turn', by: 0 },
      ],
    })
    expect(only(doingOf(exiled, at(viewer)))).toMatchObject({ kind: 'playable', label, words })
  })

  it.each([
    [["Can't block"], "Can't block"],
    [["Can't attack", "Can't block"], "Can't attack or block"],
    [['Loses all abilities, Becomes 1/1'], 'No abilities'],
    [['Loses Flying'], 'No flying'],
    [["+2/+2, Can't block"], "Can't block"],
  ])('labels the restrictions of %j', (effects, label) => {
    const found = only(doingOf(object({ modifiers: effects.map((effect) => change(effect)) }), at(0)))
    expect(found).toMatchObject({ kind: 'restrict', label })
  })

  it('names the players a restriction is about', () => {
    const modifiers = [change("Can't attack", { players: [0] }), change('Goaded by', { players: [1], by: 1 })]
    const words = (viewer: number) => only(doingOf(object({ modifiers }), at(viewer)))
    expect(words(0).label).toBe("Can't attack you, Goaded")
    expect(words(2).label).toBe("Can't attack Ana, Goaded")
    expect(words(2).words).toContain('Goaded by Bo (Source): it attacks each combat if able')
  })

  it('marks a keyword only when the card has it and nothing else tells it', () => {
    const modifiers = [change('+3/+3, Trample', { duration: 'until end of turn' })]
    expect(only(doingOf(object({ modifiers, keywords: ['Trample'] }), at(0)))).toMatchObject({
      kind: 'grant',
      label: 'Trample',
      words: 'Has trample until end of turn (Source)',
    })
    expect(doingOf(object({ modifiers }), at(0))).toEqual([])
    const worn = [change('Flying', { sources: [9] })]
    expect(doingOf(object({ modifiers: worn, keywords: ['Flying'], attachments: [9] }), at(0))).toEqual([])
  })

  it.each([
    ['Sacrifice it at the beginning of the next end step.', 'Sacrifice'],
    ['At the beginning of the next end step, exile it.', 'Exile'],
    ['Something else.', 'Waits'],
  ])('says what waits for it: %s', (text, label) => {
    const waits = [{ source: 'Sneak Attack', controller: 0, waits: true, text, about: [1] }]
    const mark = only(doingOf(object(), at(1, waits)))
    expect(mark).toMatchObject({ kind: 'leaves', label, soon: true })
    expect(mark.words).toBe(`${text.replace(/\.$/, '')} (Sneak Attack)`)
  })

  it('puts what matters most first and counts what has no room', () => {
    const waits = [{ source: 'Sneak Attack', controller: 0, waits: true, text: 'Sacrifice it.', about: [1] }]
    const busy = object({
      zone: 'Battlefield',
      controller: 1,
      chosen: { Color: 'Blue' },
      exiled_with: [50],
      modifiers: [change("Can't block")],
    })
    const all = doingOf(busy, at(0, waits))
    expect(all.map((one) => one.kind)).toEqual(['restrict', 'leaves', 'owner', 'holds', 'chosen'])
    expect(fitDoings(all, 2).shown).toHaveLength(2)
    expect(fitDoings(all, 2).rest).toHaveLength(3)
    expect(fitDoings(all, -1).shown).toHaveLength(0)
  })
})

describe('the words of a duration and an effect', () => {
  it.each([
    ['until end of turn', 1, 'until end of turn'],
    ['until your next turn', 1, "until Bo's next turn"],
    ['until your next turn', 0, 'until your next turn'],
    ['for as long as you control Source', 1, 'for as long as Bo controls Source'],
  ])('%s by seat %i', (duration, by, words) => {
    expect(durationWords(duration, by, at(0))).toBe(words)
  })

  it('keeps a quoted ability in one part', () => {
    expect(effectParts('+1/+1, Has “{T}: Add {G}, then draw.”, Flying')).toEqual([
      '+1/+1',
      'Has “{T}: Add {G}, then draw.”',
      'Flying',
    ])
  })
})

describe('piles of equal permanents', () => {
  const states: readonly (readonly [string, Partial<ObjectView>, boolean])[] = [
    ['plain', {}, false],
    ['chosen', { chosen: { Color: 'Red' } }, false],
    ['secret', { chosen_secretly: true }, false],
    ['holding', { exiled_with: [50] }, false],
    ['restricted', { modifiers: [change("Can't block")] }, false],
    ['restricted for others', { modifiers: [change("Can't attack", { players: [2] })] }, false],
    ['waiting', {}, true],
  ]

  it('keeps permanents with different marks apart and equal ones together', () => {
    const list = states.flatMap(([, over, waits], index) =>
      [0, 1].map((copy) => ({
        ...object({ kind: 'Token', zone: 'Battlefield', ...over }),
        id: 100 + index * 2 + copy,
        waits,
      })),
    )
    const stacks = groupPermanents(list)
    expect(stacks).toHaveLength(states.length)
    expect(stacks.every((stack) => stack.members.length === 2)).toBe(true)
    const keys = states.map(([, over, waits]) => JSON.stringify(doingKey(object(over), waits)))
    expect(new Set(keys).size).toBe(states.length)
  })
})
