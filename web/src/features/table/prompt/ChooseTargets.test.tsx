/** Goal: for every kind of target decision (one target, up to some, a range, players, objects the table draws and objects it does not, 2 to 12 seats) the legal cards are marked and the rest of the viewer dimmed; a click on a card or a button of the list chooses a target and again takes it back, one target or up to one answers on the press with no Confirm, while a full choice of several closes the rest and Confirm waits for the minimum and sends the targets in the order chosen, once; Undo and Remove take targets back; Cancel takes a spell back and a triggered ability has none; and the sentence names the source and the words of the specification, and why the engine offers fewer targets than the card allows. */
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Fixture } from '@/features/table/dev/fixture'
import type { ObjectId, ObjectView, Target, TargetOptions } from '@/protocol/generated'
import { distinctTargets } from './targetText'
import { must } from '@/test-utils/batches'
import { creaturesOf, fixtureOf, ownOf, renderDecision } from '@/test-utils/combatTable'
import { drawnOnTable } from './drawnCards'
import { possessive } from './targetText'

/** What a screen reader calls a button: its label, else its text. */
const nameOf = (button: HTMLElement): string => {
  const read = button.cloneNode(true) as HTMLElement
  // The key drawn on a button is no part of its name.
  for (const hint of read.querySelectorAll('[data-slot="key-hint"]')) hint.remove()
  return button.getAttribute('aria-label') ?? read.textContent ?? ''
}
/** A button that cannot be pressed now: disabled, or a card whose choice is full. */
const isClosed = (button: HTMLElement): boolean =>
  button.matches(':disabled') ||
  button.getAttribute('aria-disabled') === 'true' ||
  // A card of the table that is no longer offered loses its legal mark.
  (button.hasAttribute('data-object-id') && button.getAttribute('data-highlight') !== 'legal')

const objects = (ids: readonly ObjectId[]): Target[] => ids.map((id) => ({ Object: { id, counter: 0 } }))
const objectOf = (target: Target): ObjectId | undefined => ('Object' in target ? target.Object.id : undefined)
const players = (seats: number): Target[] => Array.from({ length: seats }, (_, seat) => ({ Player: seat }))

interface Spec {
  name: string
  seats: number
  legal(fixture: Fixture): Target[]
  min: number
  max: number
}

const SPECS: Spec[] = [
  {
    name: 'one creature of the next seat',
    seats: 2,
    legal: (f) => objects(creaturesOf(f, 1).slice(0, 4)),
    min: 1,
    max: 1,
  },
  {
    name: 'a player or a creature, at 3 seats',
    seats: 3,
    legal: (f) => [...players(3), ...objects(creaturesOf(f, 1).slice(0, 3))],
    min: 1,
    max: 1,
  },
  {
    name: 'up to two creatures',
    seats: 2,
    legal: (f) => objects(creaturesOf(f, 1).slice(0, 5)),
    min: 0,
    max: 2,
  },
  {
    name: 'one to three creatures of the viewer and an opponent',
    seats: 4,
    legal: (f) => objects([...creaturesOf(f, 0).slice(0, 2), ...creaturesOf(f, 2).slice(0, 3)]),
    min: 1,
    max: 3,
  },
  { name: 'exactly two players, at 4 seats', seats: 4, legal: () => players(4), min: 2, max: 2 },
  {
    name: 'creatures at 12 seats, some on a seat that is not drawn',
    seats: 12,
    legal: (f) => objects([...creaturesOf(f, 1).slice(0, 2), ...creaturesOf(f, 7).slice(0, 2)]),
    min: 1,
    max: 2,
  },
]

/** The viewer's own spell on the stack of the fixture. */
const spellOf = (fixture: Fixture): ObjectView =>
  must(fixture.view.objects.find((object) => object.zone === 'Stack' && object.controller === 0))

function mount(
  spec: Pick<Spec, 'seats' | 'min' | 'max'> & { legal: Target[] },
  over: Partial<TargetOptions> = {},
) {
  const fixture = fixtureOf(spec.seats)
  const options: TargetOptions = {
    source: spellOf(fixture).id,
    spec: 0,
    legal: spec.legal,
    min: spec.min,
    max: spec.max,
    can_cancel: true,
    wording: 'target creature',
    ...over,
  }
  const table = renderDecision({ ChooseTargets: options }, { seats: spec.seats })
  const group = (): HTMLElement => screen.getByRole('group', { name: 'Legal targets' })
  /** The buttons of the legal targets in the order the engine gave them, each once: a player is a button, an object its card. */
  const listed = (): HTMLElement[] => {
    // Objects on the table are pressed there; the group holds the players and the cards the table does not draw.
    const shown = screen.queryByRole('group', { name: 'Legal targets' })
    const buttons = shown === null ? [] : within(shown).queryAllByRole('button')
    const players = buttons.filter((button) => !button.hasAttribute('data-candidate'))
    const cards = new Map(
      buttons
        .filter((button) => button.hasAttribute('data-candidate'))
        .map((button) => [Number(button.getAttribute('data-candidate')), button] as const),
    )
    const seen = new Set<string>()
    // The viewer, seat 0, stands behind the opponents (`opponentsFirst`).
    const seats = distinctTargets(options.legal).flatMap((target) =>
      'Player' in target ? [target.Player] : [],
    )
    const places = [...seats.filter((seat) => seat !== 0), ...seats.filter((seat) => seat === 0)]
    return options.legal.flatMap((target) => {
      const key = JSON.stringify(target)
      if (seen.has(key)) return []
      seen.add(key)
      const button =
        'Object' in target
          ? drawnOnTable(target.Object.id)
            ? table.card(target.Object.id)
            : cards.get(target.Object.id)
          : players[places.indexOf(target.Player)]
      return button === undefined ? [] : [button]
    })
  }
  const chosenList = (): HTMLElement | null => screen.queryByRole('list', { name: 'Your targets' })
  const chosen = (): HTMLElement[] => {
    const list = chosenList()
    return list === null ? [] : within(list).getAllByRole('listitem')
  }
  const confirm = (): HTMLElement => screen.getByRole('button', { name: /^(Confirm targets|Choose none)$/ })
  /** Chooses the target at `index` of the legal list as a person would: its card when the table draws one. */
  const choose = async (index: number): Promise<void> => {
    const target = must(options.legal[index])
    if ('Object' in target && drawnOnTable(target.Object.id))
      await table.user.click(table.card(target.Object.id))
    else await table.user.click(must(listed()[index]))
  }
  return { ...table, fixture, options, group, listed, chosen, chosenList, confirm, choose }
}

const withSpec = (spec: Spec) => mount({ ...spec, legal: spec.legal(fixtureOf(spec.seats)) })

describe('what is marked', () => {
  it.each(SPECS)('with $name the legal cards are legal and the rest of the viewer is dimmed', (spec) => {
    const { marks, options, fixture, hasCard } = withSpec(spec)
    const legal = new Set(options.legal.flatMap((target) => ('Object' in target ? [target.Object.id] : [])))
    const expected = new Map<ObjectId, string>(
      ownOf(fixture).map((id) => [id, legal.has(id) ? 'legal' : 'dimmed']),
    )
    for (const id of legal) if (hasCard(id)) expected.set(id, 'legal')
    expect(marks()).toEqual(expected)
  })

  it.each(SPECS)(
    'with $name the list holds each legal target once, in the order given, none pressed',
    (spec) => {
      const { listed, options } = withSpec(spec)
      expect(listed()).toHaveLength(options.legal.length)
      for (const button of listed()) expect(button).toHaveAttribute('aria-pressed', 'false')
    },
  )
})

describe('choosing', () => {
  it.each([
    [1, 1, true],
    [0, 1, true],
    [1, 2, false],
    [0, 2, false],
    [2, 2, false],
  ])('targets %i to %i answer on the press: %s', async (min, max, press) => {
    const legal = objects(creaturesOf(fixtureOf(2), 1).slice(0, 3))
    const { choose, answer } = mount({ seats: 2, legal, min, max })
    const own = document.querySelector('[data-slot="no-target"]')
    const buttons = screen.queryAllByRole('button', { name: /^(Confirm targets|Choose none)$/ })
    // An exact number is answered by its last press: no button stands there that could never be pressed.
    expect(buttons.filter((button) => button !== own)).toHaveLength(press || min === max ? 0 : 1)
    expect(own !== null).toBe(press && min === 0)
    await choose(1)
    if (press) expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: [legal[1]] } })
    else expect(answer).not.toHaveBeenCalled()
  })

  it('sends no target for up to one when "Choose none" is pressed', async () => {
    const legal = objects(creaturesOf(fixtureOf(2), 1).slice(0, 2))
    const { answer, user } = mount({ seats: 2, legal, min: 0, max: 1 })
    await user.click(screen.getByRole('button', { name: 'Choose none' }))
    expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: [] } })
  })

  it.each(SPECS.filter((spec) => spec.max > 1))(
    'with $name each choice marks, lists and counts, and Confirm sends them once in order',
    async (spec) => {
      const table = withSpec(spec)
      const { options, marks, hasCard, listed, chosen, confirm, choose, text, answer, user } = table
      const picks = Math.min(spec.max, options.legal.length)
      const waiting = (): boolean =>
        spec.min === spec.max && chosen().length < spec.min ? true : confirm().matches(':disabled')
      expect(waiting()).toBe(spec.min > 0)
      for (let i = 0; i < picks; i += 1) {
        await choose(i)
        const target = must(options.legal[i])
        if ('Object' in target && hasCard(target.Object.id))
          expect(marks().get(target.Object.id)).toBe('selected')
        expect(listed()[i]).toHaveAttribute('aria-pressed', 'true')
        expect(chosen()).toHaveLength(i + 1)
        expect(waiting()).toBe(i + 1 < spec.min)
      }
      if (picks > 0) expect(text()).toContain(`${picks} ${picks === 1 ? 'target' : 'targets'} chosen`)
      await user.click(confirm())
      expect(answer).toHaveBeenCalledTimes(1)
      expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: options.legal.slice(0, picks) } })
    },
  )

  it.each(SPECS.filter((spec) => spec.max > 1))(
    'with $name a full choice disables the other buttons and unmarks the other cards until a target is taken back',
    async (spec) => {
      const { options, marks, hasCard, listed, choose, user } = withSpec(spec)
      for (let i = 0; i < spec.max; i += 1) await choose(i)
      const rest = options.legal.slice(spec.max)
      for (const [offset, target] of rest.entries()) {
        expect(isClosed(must(listed()[spec.max + offset]))).toBe(true)
        if ('Object' in target && hasCard(target.Object.id)) {
          expect(marks().get(target.Object.id)).not.toBe('legal')
        }
      }
      // A click that would be the third target changes nothing.
      if (rest[0] !== undefined) {
        await choose(spec.max)
        expect(listed().filter((b) => b.getAttribute('aria-pressed') === 'true')).toHaveLength(spec.max)
      }
      await user.click(must(listed()[0]))
      expect(listed()[0]).toHaveAttribute('aria-pressed', 'false')
      for (let i = spec.max; i < listed().length; i += 1) expect(isClosed(must(listed()[i]))).toBe(false)
    },
  )

  it.each(SPECS.filter((spec) => spec.max === 1))(
    'with $name a press sends that target once, and a second press sends nothing more',
    async (spec) => {
      const { options, choose, answer } = withSpec(spec)
      await choose(1)
      await choose(0)
      expect(answer).toHaveBeenCalledTimes(1)
      expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: [options.legal[1]] } })
    },
  )

  it('takes a target back with Undo (the last one) and with Remove (the one on its row)', async () => {
    const { listed, chosen, chosenList, choose, user } = mount({
      seats: 2,
      legal: players(2).concat(objects(creaturesOf(fixtureOf(2), 1).slice(0, 2))),
      min: 0,
      max: 3,
    })
    const undo = (): HTMLElement => screen.getByRole('button', { name: 'Undo' })
    expect(undo()).toBeDisabled()
    for (const index of [0, 1, 2]) await choose(index)
    expect(chosen()).toHaveLength(3)
    await user.click(undo())
    expect(listed().map((b) => b.getAttribute('aria-pressed'))).toEqual(['true', 'true', 'false', 'false'])
    await user.click(within(must(chosenList())).getByRole('button', { name: /^Remove Alice/ }))
    expect(listed().map((b) => b.getAttribute('aria-pressed'))).toEqual(['false', 'true', 'false', 'false'])
    expect(chosen()).toHaveLength(1)
    await user.click(undo())
    expect(chosenList()).toBeNull()
    expect(undo()).toBeDisabled()
  })

  it('draws a chosen target, player or card, in the chosen colour with a check, and the rest as offered', async () => {
    const { listed, choose } = mount({
      seats: 2,
      legal: players(2).concat(objects(creaturesOf(fixtureOf(2), 1).slice(0, 2))),
      min: 0,
      max: 4,
    })
    await choose(0)
    await choose(2)
    const [chosenPlayer, otherPlayer, chosenCard, otherCard] = listed()
    expect(chosenPlayer).toHaveClass('bg-selected')
    expect(chosenPlayer?.querySelector('svg')).not.toBeNull()
    expect(otherPlayer).not.toHaveClass('bg-selected')
    expect(otherPlayer?.querySelector('svg')).toBeNull()
    for (const [button, on] of [
      [chosenCard, true],
      [otherCard, false],
    ] as const) {
      expect(button?.classList.contains('ring-selected')).toBe(on)
      expect(button?.querySelector('[data-slot="chosen-mark"]') !== null).toBe(on)
    }
  })

  it('sends an empty choice when up to some are asked for and none is chosen', async () => {
    const { confirm, answer, user } = withSpec(must(SPECS[2]))
    expect(confirm()).toBeEnabled()
    await user.click(confirm())
    expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: [] } })
  })

  it('sends a double click on Confirm as one answer', async () => {
    const { confirm, choose, answer, user } = withSpec(must(SPECS[2]))
    await choose(0)
    await user.dblClick(confirm())
    expect(answer).toHaveBeenCalledTimes(1)
  })
})

describe('the sentence and the way out', () => {
  const two = { seats: 2, legal: objects(creaturesOf(fixtureOf(2), 1).slice(0, 2)), min: 1, max: 1 }

  it('names the spell and asks in the words of the specification', () => {
    const { text, fixture } = mount(two, { wording: 'target creature you do not control' })
    expect(text()).toBe(`${spellOf(fixture).name}: choose target creature you do not control.`)
  })

  it('says how many targets are asked for when the engine gave no words', () => {
    const { text, fixture } = mount({ ...two, min: 0, max: 2 }, { wording: '' })
    expect(text()).toBe(`${spellOf(fixture).name}: choose up to 2 targets.`)
  })

  it('takes a spell back with Cancel, which nothing is paid for yet', async () => {
    const { answer, user } = mount(two)
    await user.click(screen.getByRole('button', { name: 'Cancel the spell' }))
    expect(answer).toHaveBeenCalledWith('Undo')
  })

  it('calls the way out of an activated ability the ability', () => {
    const fixture = fixtureOf(2)
    const permanent = must(fixture.view.objects.find((o) => o.zone === 'Battlefield' && o.controller === 0))
    mount(two, { source: permanent.id })
    expect(screen.getByRole('button', { name: 'Cancel the ability' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Cancel the spell' })).toBeNull()
  })

  it('has no way out of a triggered ability, which names its source', () => {
    const fixture = fixtureOf(2)
    const permanent = must(fixture.view.objects.find((o) => o.zone === 'Battlefield' && o.controller === 0))
    const { text } = mount(two, { source: permanent.id, can_cancel: false, triggered: true })
    expect(text()).toBe(`${possessive(permanent.name)} ability: choose target creature.`)
    expect(screen.queryByRole('button', { name: /^Cancel/ })).toBeNull()
  })

  it('names an ability whose source the view does not hold', () => {
    const { text } = mount(two, { source: 999_999, can_cancel: false, triggered: true })
    expect(text()).toBe('A triggered ability: choose target creature.')
  })

  it.each([true, false])(
    'offers Confirm for an exact number that can be taken back (%s) only once it can be pressed',
    async (can_cancel) => {
      const { confirm, choose } = mount({ ...two, min: 2, max: 2 }, { wording: '', can_cancel })
      const there = (): boolean => screen.queryByRole('button', { name: /^Confirm targets/ }) !== null
      expect(there()).toBe(!can_cancel)
      await choose(0)
      expect(there()).toBe(!can_cancel)
      await choose(1)
      expect(confirm()).toBeEnabled()
    },
  )

  it('is quiet while it would choose none, and the main button once it sends a target', async () => {
    const { confirm, choose } = mount({ ...two, min: 0, max: 2 }, { can_cancel: false, triggered: true })
    expect(confirm()).toHaveAttribute('data-variant', 'outline')
    await choose(0)
    expect(confirm()).toHaveAttribute('data-variant', 'default')
  })

  it('keeps Confirm shut until enough are chosen, and says how many more it takes', async () => {
    const { text, confirm, choose } = mount(
      { ...two, min: 2, max: 2 },
      { wording: '', can_cancel: false, triggered: true },
    )
    expect(confirm()).toBeDisabled()
    await choose(0)
    expect(text()).toContain('1 of 2 targets chosen. Choose 1 more.')
    expect(confirm()).toBeDisabled()
    await choose(1)
    expect(text()).toContain('2 targets chosen. Confirm the targets, or take one back.')
    expect(confirm()).toBeEnabled()
  })
})

describe('what a button says of its target', () => {
  it('names a player by name, the viewer as "you", and an object with its power and toughness and whose it is', () => {
    const fixture = fixtureOf(3)
    const [creature] = creaturesOf(fixture, 1)
    const { listed } = mount({
      seats: 3,
      legal: [{ Player: 0 }, { Player: 2 }, ...objects([must(creature)])],
      min: 1,
      max: 1,
    })
    const [you, cy, card] = listed()
    expect([you, cy].map((button) => nameOf(must(button)))).toEqual(['Alice (you)', 'Cy'])
    // A creature on the table is pressed there, its own card; no picture repeats it.
    expect(card).toHaveAttribute('data-object-id', String(creature))
    expect(card?.hasAttribute('data-candidate')).toBe(false)
  })

  it('says where a card is that the table does not draw it in: on the stack, in a graveyard, in exile', async () => {
    const fixture = fixtureOf(2)
    const spell = must(fixture.view.objects.find((o) => o.zone === 'Stack' && o.controller === 1))
    const card = must(
      fixture.view.objects.find((o) => typeof o.zone === 'object' && 'Graveyard' in o.zone && o.owner === 1),
    )
    const exiled = must(fixture.view.objects.find((o) => o.zone === 'Exile'))
    const { listed, hasCard, answer, user } = mount({
      seats: 2,
      legal: objects([spell.id, card.id, exiled.id]),
      min: 1,
      max: 1,
    })
    const stats = (o: ObjectView): string => (o.power === null ? '' : ` ${o.power}/${o.toughness}`)
    expect(listed().map(nameOf)).toEqual([
      `${spell.name}${stats(spell)} (on the stack, Bo)`,
      `${card.name}${stats(card)} (in Bo's graveyard)`,
      `${exiled.name}${stats(exiled)} (in exile)`,
    ])
    expect(hasCard(card.id)).toBe(false)
    await user.click(must(listed()[1]))
    expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: objects([card.id]) } })
  })

  it('leaves objects that share a name to their own cards on the table, each pressed in its place', () => {
    const fixture = fixtureOf(2)
    const byName = new Map<string, ObjectId[]>()
    for (const object of fixture.view.objects) {
      if (object.zone !== 'Battlefield' || object.controller !== 1) continue
      byName.set(object.name, [...(byName.get(object.name) ?? []), object.id])
    }
    const [, ids] = must([...byName].find(([, list]) => list.length >= 3))
    const { listed } = mount({ seats: 2, legal: objects(ids.slice(0, 3)), min: 1, max: 1 })
    expect(listed().map((button) => Number(button.getAttribute('data-object-id')))).toEqual(ids.slice(0, 3))
    expect(
      screen.queryByRole('group', { name: 'Legal targets' })?.querySelector('[data-candidate]') ?? null,
    ).toBeNull()
  })

  it('lists a target once when the engine lists it twice', () => {
    const [id] = creaturesOf(fixtureOf(2), 1)
    const { listed } = mount({ seats: 2, legal: objects([must(id), must(id)]), min: 1, max: 1 })
    expect(listed()).toHaveLength(1)
  })

  it.each([
    [undefined, ''],
    [{ PaidFor: 1 }, 'You can pay for 1 target at most.'],
    [{ PaidFor: 2 }, 'You can pay for 2 targets at most.'],
    ['OnlyNow' as const, 'Only with these targets can you cast it now.'],
    ['Ce8Taxed' as const, 'The other targets cost more than you can pay.'],
    [{ Ce8Capped: { mana: 2, life: 0, taxes: [] } }, 'Some of them together cost more than you can pay.'],
  ])('says why fewer targets are offered than the card allows (%j)', (why, words) => {
    mount(
      { seats: 2, legal: objects(creaturesOf(fixtureOf(2), 1).slice(0, 4)), min: 1, max: 2 },
      { ce7_why: why },
    )
    const line = must(document.querySelector<HTMLElement>('[data-slot="decision-line"]'))
    expect(line.textContent ?? '').toContain(words)
    expect((line.textContent ?? '').includes('at most.')).toBe(typeof why === 'object' && 'PaidFor' in why)
  })

  it.each([2, 4])(
    'dims a target that leaves no later one, says why and takes no press on it, at %i seats',
    async (seats) => {
      const [out, ...rest] = objects(creaturesOf(fixtureOf(seats), 1).slice(0, 4))
      const wants = 'other target creature that player controls'
      const { user, card, answer } = mount(
        { seats, legal: rest, min: 1, max: 1 },
        { barred: [{ target: must(out), wants }] },
      )
      const line = must(document.querySelector<HTMLElement>('[data-slot="decision-line"]'))
      expect(line.textContent ?? '').toContain(`No ${wants}.`)
      const button = card(must(objectOf(must(out))))
      expect(button).toHaveAttribute('data-highlight', 'dimmed')
      expect(button.getAttribute('aria-label')).toContain(`No ${wants}`)
      await user.click(button)
      expect(answer).not.toHaveBeenCalled()
    },
  )
})

describe('the targets of a question to harm', () => {
  const seatsOf = (root: HTMLElement): (string | null)[] =>
    [...root.querySelectorAll('[data-slot="card-group"]')].map((group) => group.getAttribute('data-seat'))
  const mixed = (harms: boolean, holders: readonly number[], teams?: number[]) => {
    const fixture = fixtureOf(12)
    const shown: Fixture =
      teams === undefined
        ? fixture
        : {
            ...fixture,
            view: {
              ...fixture.view,
              house_rules: { ...fixture.view.house_rules, teams: { mode: 'teams', seats: teams } },
            },
          }
    const options: TargetOptions = {
      source: spellOf(fixture).id,
      spec: 0,
      legal: objects(holders.flatMap((seat) => creaturesOf(fixture, seat).slice(0, 2))),
      min: 1,
      max: 1,
      can_cancel: true,
      wording: 'target creature',
    }
    return renderDecision(
      { ChooseTargets: options },
      {
        fixture: shown,
        // A phone offers the cards it does not draw in a window.
        options: { viewport: { width: 390, height: 844 } },
        asking: { name: 'Doom Blade', ...(harms ? { harms } : {}) },
      },
    ).container
  }

  it.each([
    [false, [0, 3, 7], undefined, ['0', '3', '7']],
    [true, [0, 3, 7], undefined, ['3', '7', '0']],
    [true, [0, 3, 7, 11], [0, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1], ['7', '11', '3', '0']],
    [true, [7], undefined, ['7']],
    [false, [7], undefined, [null]],
  ])('harm %s: those of seats %j with teams %j stand as %j', (harms, holders, teams, order) => {
    expect(seatsOf(mixed(harms, holders, teams))).toEqual(order)
  })
})
