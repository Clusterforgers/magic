// Goal: the Full Control menu ends with the pace settings: "End my turn by hand" shows what the server holds and asks for the other value, the auto choices ("Always pay for me" among them, and under it "Even with life, sacrifices and other costs", offered only with it) show what the server holds and ask for the one toggled, the abilities the seat always yields to are listed and a click takes one back, and the pinned stops are saved as the default of new games or reset, with the count in words.
import { screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flowPrefs, resetDefaultStops, resetFlowPrefs, saveDefaultStops } from '@/play/flowPrefs'
import type { PlayState } from '@/play/store'
import type { AutoChoices, AutoYield, Stop } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTableWithStops } from '@/test-utils/stopsPanel'

const trigger = (): HTMLElement => screen.getByRole('button', { name: 'Full Control options' })
const pinned: Stop = { side: 'Own', step: 'Main1', keep: true }
const oneTurn: Stop = { side: 'Opponent', step: 'End', keep: false }
const withState =
  (patch: Partial<PlayState>) =>
  (state: PlayState): PlayState => ({ ...state, ...patch })

beforeEach(() => {
  window.localStorage.clear()
  resetFlowPrefs()
})

describe('end my turn by hand', () => {
  it.each([true, false])(
    'held %s: checked as the server says and a click asks for the other',
    async (held) => {
      const setEndTurnByHand = vi.fn((_on: boolean) => true)
      const { user } = await renderTableWithStops({
        session: { setEndTurnByHand },
        state: withState({ endTurnByHand: held }),
      })
      await user.click(trigger())
      const item = await screen.findByRole('menuitemcheckbox', { name: /End my turn by hand/ })
      expect(item).toHaveAttribute('aria-checked', String(held))
      await user.click(item)
      expect(setEndTurnByHand).toHaveBeenCalledExactlyOnceWith(!held)
    },
  )
})

describe('auto choices', () => {
  const none: AutoChoices = { order_triggers: false, assign_damage: false, smart_stops: false }
  const all: AutoChoices = { order_triggers: true, assign_damage: true, smart_stops: true, auto_pay: true }
  const flag = {
    'Order my triggers by timestamp': 'order_triggers',
    'Assign combat damage for me': 'assign_damage',
    'Stop where my permanents can act': 'smart_stops',
    'Always pay for me': 'auto_pay',
    'Even with life, sacrifices and other costs': 'auto_pay_all',
    'Always show the payment': 'show_payment',
    'Pay for me when nothing I hold needs the mana': 'pay_settled',
    'Skip stops with nothing new to do': 'skip_idle',
  } as const
  it.each([
    ['Order my triggers by timestamp', none, { ...none, order_triggers: true }],
    ['Assign combat damage for me', none, { ...none, assign_damage: true }],
    ['Stop where my permanents can act', none, { ...none, smart_stops: true }],
    ['Always pay for me', none, { ...none, auto_pay: true }],
    ['Always show the payment', none, { ...none, show_payment: true }],
    ['Always show the payment', { ...none, show_payment: true }, { ...none, show_payment: false }],
    ['Pay for me when nothing I hold needs the mana', none, { ...none, pay_settled: true }],
    [
      'Pay for me when nothing I hold needs the mana',
      { ...none, pay_settled: true },
      { ...none, pay_settled: false },
    ],
    ['Skip stops with nothing new to do', none, { ...none, skip_idle: true }],
    ['Skip stops with nothing new to do', { ...all, skip_idle: true }, { ...all, skip_idle: false }],
    ['Order my triggers by timestamp', all, { ...all, order_triggers: false }],
    ['Assign combat damage for me', all, { ...all, assign_damage: false }],
    ['Stop where my permanents can act', all, { ...all, smart_stops: false }],
    ['Always pay for me', all, { ...all, auto_pay: false }],
    [
      'Even with life, sacrifices and other costs',
      { ...none, auto_pay: true },
      { ...none, auto_pay: true, auto_pay_all: true },
    ],
    [
      'Even with life, sacrifices and other costs',
      { ...all, auto_pay_all: true },
      { ...all, auto_pay_all: false },
    ],
  ] as const)('%s from %o asks for %o', async (name, held, asked) => {
    const setAutoChoices = vi.fn((_choices: AutoChoices) => true)
    const { user } = await renderTableWithStops({
      session: { setAutoChoices },
      state: withState({ autoChoices: held }),
    })
    await user.click(trigger())
    const item = await screen.findByRole('menuitemcheckbox', { name })
    const on = held[flag[name]] === true
    expect(item).toHaveAttribute('aria-checked', String(on))
    await user.click(item)
    expect(setAutoChoices).toHaveBeenCalledExactlyOnceWith(asked)
  })

  it('offers "Even with life, sacrifices and other costs" only with "Always pay for me" on, unchecked while off', async () => {
    const { user } = await renderTableWithStops({
      state: withState({ autoChoices: { ...none, auto_pay_all: true } }),
    })
    await user.click(trigger())
    const item = await screen.findByRole('menuitemcheckbox', {
      name: 'Even with life, sacrifices and other costs',
    })
    expect(item).toHaveAttribute('aria-disabled', 'true')
    expect(item).toHaveAttribute('aria-checked', 'false')
  })
})

describe('a payment setting that another one leaves nothing to decide', () => {
  const SHOW = 'Always show the payment'
  const SETTLED = 'Pay for me when nothing I hold needs the mana'
  it.each([
    [SHOW, 'everything is paid for the seat', { auto_pay: true, show_payment: true }],
    [SETTLED, 'everything is paid for the seat', { auto_pay: true, pay_settled: true }],
    [SETTLED, 'every payment is shown', { show_payment: true, pay_settled: true }],
  ])('%s is off and out of reach while %s', async (name, _while, held) => {
    const { user } = await renderTableWithStops({
      state: withState({
        autoChoices: { order_triggers: false, assign_damage: false, smart_stops: false, ...held },
      }),
    })
    await user.click(trigger())
    const item = await screen.findByRole('menuitemcheckbox', { name })
    expect(item).toHaveAttribute('aria-disabled', 'true')
    expect(item).toHaveAttribute('aria-checked', 'false')
  })
})

describe('always yielding to', () => {
  const warden: AutoYield = {
    name: 'Soul Warden',
    text: 'Whenever another creature enters, you gain 1 life.',
  }
  const ornithopter: AutoYield = { name: 'Ornithopter', text: '' }

  it('lists nothing while the seat yields to no ability', async () => {
    const { user } = await renderTableWithStops({ state: withState({ autoYields: [] }) })
    await user.click(trigger())
    await screen.findByRole('menuitemcheckbox', { name: /End my turn by hand/ })
    expect(screen.queryByText('Always yielding to')).toBeNull()
  })

  it.each([
    [[warden], 0, 'Stop yielding to Soul Warden: Whenever another creature enters, you gain 1 life.'],
    [[warden, ornithopter], 1, 'Stop yielding to Ornithopter'],
  ] as const)('lists %o and a click on item %i (%s) takes that one back', async (held, at, name) => {
    const clearAutoYield = vi.fn((_ability: AutoYield) => true)
    const { user } = await renderTableWithStops({
      session: { clearAutoYield },
      state: withState({ autoYields: [...held] }),
    })
    await user.click(trigger())
    expect(await screen.findByText('Always yielding to')).toBeInTheDocument()
    const items = screen.getAllByRole('menuitem', { name: /^Stop yielding to/ })
    expect(items).toHaveLength(held.length)
    expect(items[at]).toHaveAccessibleName(name)
    await user.click(must(items[at]))
    expect(clearAutoYield).toHaveBeenCalledExactlyOnceWith(held[at])
  })
})

describe('default stops', () => {
  it('says the two pinned by default for a viewer who saved none', async () => {
    const { user } = await renderTableWithStops({ state: withState({ stops: [] }) })
    await user.click(trigger())
    expect(await screen.findByText('Default: 2 pinned stops')).toBeInTheDocument()
  })

  it('saves the pinned stops only, and says how many are saved', async () => {
    resetDefaultStops()
    const { user } = await renderTableWithStops({ state: withState({ stops: [pinned, oneTurn] }) })
    await user.click(trigger())
    expect(await screen.findByText('No default stops')).toBeInTheDocument()
    await user.click(await screen.findByRole('menuitem', { name: 'Save pinned stops as default' }))
    expect(flowPrefs().defaultStops).toEqual([pinned])
    await user.click(trigger())
    expect(await screen.findByText('Default: 1 pinned stop')).toBeInTheDocument()
  })

  it.each([
    ['no pinned stop to save', [oneTurn], 'Save pinned stops as default'],
    ['no default to reset', [pinned], 'Reset default stops'],
  ] as const)('is disabled with %s', async (_, stops, name) => {
    resetDefaultStops()
    const { user } = await renderTableWithStops({ state: withState({ stops: [...stops] }) })
    await user.click(trigger())
    expect(await screen.findByRole('menuitem', { name })).toHaveAttribute('aria-disabled', 'true')
  })

  it('reset forgets the saved default', async () => {
    saveDefaultStops([pinned])
    const { user } = await renderTableWithStops()
    await user.click(trigger())
    await user.click(await screen.findByRole('menuitem', { name: 'Reset default stops' }))
    expect(flowPrefs().defaultStops).toEqual([])
  })
})
