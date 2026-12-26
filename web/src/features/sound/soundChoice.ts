/** The sounds as one choice of three, for the menus; the settings page has the same as two switches and the volume. */
import { setSoundsOn, setTableSoundsOn, useSoundsOn, useTableSoundsOn } from './soundPrefs'

/** What plays: nothing, only the cues that call this player, or the table too. */
export type SoundChoice = 'off' | 'calls' | 'all'

/** The choices in the order they are offered. */
export const SOUND_CHOICES: ReadonlyArray<{ value: SoundChoice; label: string }> = [
  { value: 'all', label: 'On' },
  { value: 'calls', label: 'My turn only' },
  { value: 'off', label: 'Off' },
]

/** The choice in force, followed across tabs. */
export function useSoundChoice(): SoundChoice {
  const on = useSoundsOn()
  const table = useTableSoundsOn()
  return on ? (table ? 'all' : 'calls') : 'off'
}

/** Sets the choice in this browser; Off keeps whether the table played, for the settings page's switches. */
export function setSoundChoice(choice: SoundChoice): void {
  setSoundsOn(choice !== 'off')
  if (choice !== 'off') setTableSoundsOn(choice === 'all')
}
