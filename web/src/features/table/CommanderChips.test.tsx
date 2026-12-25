// Goal: a line pod's tax and damage chips read whole at every pod width: they never shrink, and a pod under 28 rem
// shows each chip's short form in place of its full words, while chips elsewhere keep one truncating line.
import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ObjectView, PlayerView } from '@/protocol/generated'
import { DamageChips, TaxChips, damageChips, taxChips } from './CommanderChips'

const named = (names: Record<number, string>) =>
  Object.fromEntries(Object.entries(names).map(([id, name]) => [id, { name } as ObjectView]))

const seat = (part: Partial<PlayerView>): PlayerView => part as PlayerView

describe('the short form of a commander chip', () => {
  it.each([
    ['one commander with tax', [{ object: 1, casts: 2, tax: 4 }], ['+4']],
    ['one commander cast for free', [{ object: 1, casts: 1, tax: 0 }], ['1×']],
    [
      'partners, named apart',
      [
        { object: 1, casts: 2, tax: 4 },
        { object: 2, casts: 1, tax: 2 },
      ],
      ['Tymna +4', 'Thrasios +2'],
    ],
    ['a commander never cast', [{ object: 1, casts: 0, tax: 0 }], []],
  ])('tax of %s', (_, commanders, brief) => {
    const objects = named({ 1: 'Tymna the Weaver', 2: 'Thrasios, Triton Hero' })
    const chips = taxChips(seat({ commanders: commanders as PlayerView['commanders'] }), objects)
    expect(chips.map((chip) => chip.brief)).toEqual(brief)
  })

  it.each([
    ['Tymna the Weaver', 6, 21, 'Tymna 6/21'],
    ["Atraxa, Praetors' Voice", 20, 21, 'Atraxa 20/21'],
    ['The Ur-Dragon', 3, undefined, 'The Ur-Dragon 3'],
  ])('damage from %s', (name, damage, lethal, brief) => {
    const player = seat({
      commander_damage: [{ commander: 7, name, damage }] as PlayerView['commander_damage'],
      ...(lethal === undefined ? {} : { commander_lethal: lethal }),
    })
    expect(damageChips(player, {}).map((chip) => chip.brief)).toEqual([brief])
  })
})

describe('commander chips in a line pod', () => {
  const chip = {
    key: 1,
    text: 'Tymna the Weaver 6/21',
    figure: '6/21',
    name: 'Tymna',
    brief: 'Tymna 6/21',
    words: 'words',
  }

  it('a tax chip with a short form never shrinks and draws both forms', () => {
    const { container } = render(<TaxChips chips={[chip]} density="line" brief />)
    const drawn = container.querySelector('[data-slot="commander-tax"]')
    expect(drawn).toHaveClass('shrink-0')
    const [full, short] = [...(drawn?.querySelectorAll('span[aria-hidden="true"]') ?? [])]
    expect(full).toHaveTextContent('Tymna the Weaver 6/21')
    expect(full).toHaveClass('@max-md:hidden')
    expect(full).not.toHaveClass('truncate')
    expect(short).toHaveTextContent('Tymna 6/21')
    expect(short).toHaveClass('hidden', '@max-md:inline')
  })

  it('a damage chip lets a long name give way, never its figure', () => {
    const { container } = render(<DamageChips chips={[chip]} density="line" />)
    const [name, figure] = [
      ...(container
        .querySelector('[data-slot="commander-damage"]')
        ?.querySelectorAll('span[aria-hidden="true"]') ?? []),
    ]
    expect(name).toHaveTextContent('Tymna')
    expect(name).toHaveClass('truncate')
    expect(figure).toHaveTextContent('6/21')
    expect(figure).toHaveClass('shrink-0')
  })

  it.each([
    ['tax', TaxChips, 'commander-tax'],
    ['damage', DamageChips, 'commander-damage'],
  ] as const)('a %s chip without one keeps one truncating line', (_, Chips, slot) => {
    const { container } = render(<Chips chips={[chip]} density="line" />)
    const drawn = container.querySelector(`[data-slot="${slot}"]`)
    expect(drawn).not.toHaveClass('shrink-0')
    expect(drawn?.querySelector('[data-slot="chip-brief"]')).toBeNull()
    expect(drawn?.querySelector('span[aria-hidden="true"]')).toHaveClass('truncate')
  })
})
