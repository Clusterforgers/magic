// Goal: the menus' one choice of three and the settings page's two switches always say the same: each choice sets both, each pair of switches reads as one choice, and Off brings back what played before.
import { act, renderHook } from '@testing-library/react'
import { afterEach, expect, it } from 'vitest'
import { setSoundChoice, SOUND_CHOICES, useSoundChoice } from './soundChoice'
import { setSoundsOn, setTableSoundsOn, soundsOn, tableSoundsOn } from './soundPrefs'

afterEach(() => act(() => (setSoundsOn(true), setTableSoundsOn(true))))

it.each([
  ['all', true, true],
  ['calls', true, false],
] as const)('%s sets both switches and is back after Off', (choice, cues, table) => {
  const { result } = renderHook(useSoundChoice)
  act(() => setSoundChoice(choice))
  expect([result.current, soundsOn(), tableSoundsOn()]).toEqual([choice, cues, table])
  act(() => setSoundChoice('off'))
  expect([result.current, soundsOn(), tableSoundsOn()]).toEqual(['off', false, table])
  act(() => setSoundsOn(true))
  expect(result.current).toBe(choice)
})

it('offers every choice once', () => {
  expect(SOUND_CHOICES.map(({ value }) => value).sort()).toEqual(['all', 'calls', 'off'])
})
