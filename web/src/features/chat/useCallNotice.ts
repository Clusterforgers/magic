/** Tells the one a chat line calls by name: a sound under the settings of the sounds, and the caller in the title. */
import { useEffect } from 'react'
import { useStore } from 'zustand'
import { soundsOn, soundVolume } from '@/features/sound/soundPrefs'
import { playCue } from '@/features/sound/synth'
import { useTabHidden } from '@/hooks/useTabHidden'
import type { PlayStore } from '@/play/store'

/** Plays the sound of a call when one arrives, and gives `title` with the caller in front while the page is behind others. */
export function useCallNotice(store: PlayStore, title: string, play: typeof playCue = playCue): string {
  useEffect(
    () =>
      store.subscribe((next, prev) => {
        if (next.chatCalled !== null && next.chatCalled !== prev.chatCalled && soundsOn())
          play('called', soundVolume())
      }),
    [store, play],
  )
  const caller = useStore(store, (state) => state.chatCalled?.by?.name)
  const hidden = useTabHidden()
  return hidden && caller !== undefined ? `${caller} calls you · ${title}` : title
}
