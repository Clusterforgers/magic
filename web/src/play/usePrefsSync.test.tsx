// Goal: a signed-in account's pace preferences come from the server and are saved there on every change, never into local storage (Full Control held among them); an account with none takes the browser's, a failed load keeps the browser's, and signing out returns to local storage.
import { act, renderHook, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { PrefsApi } from '@/net/prefs'
import type { UserPrefs } from '@/protocol/generated'
import {
  AUTO_CHOICES_KEY,
  AUTO_YIELDS_KEY,
  DEFAULT_STOPS,
  DEFAULT_STOPS_KEY,
  END_TURN_KEY,
  FULL_CONTROL_KEY,
  flowPrefs,
  resetFlowPrefs,
  saveDefaultStops,
  saveAutoChoices,
  saveAutoYields,
  saveEndTurnByHand,
  saveFullControlHeld,
} from './flowPrefs'
import { DEFAULT_HAND_SORT, fullGroups } from './handSort'
import { usePrefsSync } from './usePrefsSync'

const upkeep = { side: 'Own', step: 'Upkeep', keep: true } as const
const warden = { name: 'Soul Warden', text: 'gain 1' }
const auto = { order_triggers: true, assign_damage: false, smart_stops: true }
const held: UserPrefs = {
  default_stops: [upkeep],
  end_turn_by_hand: true,
  auto_choices: auto,
  auto_yields: [warden],
  hand_sort: { by: 'Groups', groups: fullGroups(['Land', 'Artifact', 'Creature']) },
}
const none: UserPrefs = {
  default_stops: [...DEFAULT_STOPS],
  end_turn_by_hand: false,
  auto_choices: {
    order_triggers: false,
    assign_damage: false,
    smart_stops: false,
    skip_triggers: false,
    auto_pay: false,
    auto_pay_all: false,
    show_payment: false,
    pay_settled: false,
    skip_idle: false,
  },
  auto_yields: [],
  hand_sort: DEFAULT_HAND_SORT,
}

function fakeApi(load: () => Promise<UserPrefs>) {
  const saved: UserPrefs[] = []
  const api: PrefsApi = {
    load,
    save: (prefs) => {
      saved.push(prefs)
      return Promise.resolve(prefs)
    },
  }
  return { api, saved }
}

beforeEach(() => {
  window.localStorage.clear()
  resetFlowPrefs()
})

describe('usePrefsSync', () => {
  it('uses the account preferences, saves changes to the server only, and returns to storage on sign-out', async () => {
    const { api, saved } = fakeApi(() => Promise.resolve(held))
    const { rerender } = renderHook(({ on }) => usePrefsSync(on, api), { initialProps: { on: true } })
    await waitFor(() => expect(flowPrefs().endTurnByHand).toBe(true))
    expect(flowPrefs().defaultStops).toEqual([upkeep])
    expect(flowPrefs().handSort).toEqual(held.hand_sort)

    act(() => saveEndTurnByHand(false))
    await waitFor(() => expect(saved).toEqual([{ ...held, end_turn_by_hand: false }]))
    expect(window.localStorage.getItem(END_TURN_KEY)).toBeNull()

    act(() => saveDefaultStops([]))
    await waitFor(() => expect(saved).toHaveLength(2))
    expect(window.localStorage.getItem(DEFAULT_STOPS_KEY)).toBeNull()

    rerender({ on: false })
    expect(flowPrefs()).toEqual({
      defaultStops: DEFAULT_STOPS,
      endTurnByHand: false,
      autoChoices: none.auto_choices,
      autoYields: [],
      handSort: DEFAULT_HAND_SORT,
      fullControlHeld: false,
    })
  })

  it('saves a changed auto choice to the server and keeps it out of storage', async () => {
    const { api, saved } = fakeApi(() => Promise.resolve(held))
    renderHook(() => usePrefsSync(true, api))
    await waitFor(() => expect(flowPrefs().autoChoices).toEqual(auto))
    act(() => saveAutoChoices({ order_triggers: true, assign_damage: true, smart_stops: true }))
    await waitFor(() => expect(saved).toHaveLength(1))
    expect(saved[0]?.auto_choices).toEqual({ order_triggers: true, assign_damage: true, smart_stops: true })
    expect(window.localStorage.getItem(AUTO_CHOICES_KEY)).toBeNull()
  })

  it('uses the account yields and saves a change of them to the server, not to storage', async () => {
    const { api, saved } = fakeApi(() => Promise.resolve(held))
    renderHook(() => usePrefsSync(true, api))
    await waitFor(() => expect(flowPrefs().autoYields).toEqual([warden]))
    act(() => saveAutoYields([]))
    await waitFor(() => expect(saved).toHaveLength(1))
    expect(saved[0]?.auto_yields).toEqual([])
    expect(window.localStorage.getItem(AUTO_YIELDS_KEY)).toBeNull()
  })

  it('uses the account Full Control held and saves turning it off to the server, not to storage', async () => {
    const { api, saved } = fakeApi(() => Promise.resolve({ ...held, full_control_held: true }))
    renderHook(() => usePrefsSync(true, api))
    await waitFor(() => expect(flowPrefs().fullControlHeld).toBe(true))
    act(() => saveFullControlHeld(false))
    await waitFor(() => expect(saved).toEqual([held]))
    act(() => saveFullControlHeld(true))
    await waitFor(() => expect(saved[1]).toEqual({ ...held, full_control_held: true }))
    expect(window.localStorage.getItem(FULL_CONTROL_KEY)).toBeNull()
  })

  it('gives an account with no preferences the ones this browser kept', async () => {
    window.localStorage.setItem(END_TURN_KEY, 'on')
    const { api, saved } = fakeApi(() => Promise.resolve(none))
    renderHook(() => usePrefsSync(true, api))
    await waitFor(() => expect(saved).toEqual([{ ...none, end_turn_by_hand: true }]))
    expect(flowPrefs().endTurnByHand).toBe(true)
  })

  it('keeps the browser preferences when the load fails, and asks for nothing as a guest', async () => {
    window.localStorage.setItem(END_TURN_KEY, 'on')
    const failing = fakeApi(() => Promise.reject(new Error('down')))
    renderHook(() => usePrefsSync(true, failing.api))
    await act(() => Promise.resolve())
    expect(flowPrefs().endTurnByHand).toBe(true)

    const load = vi.fn(() => Promise.resolve(held))
    renderHook(() => usePrefsSync(false, fakeApi(load).api))
    expect(load).not.toHaveBeenCalled()
  })
})
