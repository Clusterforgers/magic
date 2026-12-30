import { useContext, useEffect, useRef } from 'react'
import { useGame } from '@/features/game/gameContext'
import { EFFECTS_BY_DEFAULT } from '../fx/useTableFx'
import { useSeatNamer } from '../names'
import { TableOptionsContext } from '../tableOptions'
import { feedNow } from '../later'
import type { Feed } from './feed'

/** Whether the table draws the timed turn cues, and the factor the dev route's `?slow=` stretches their times by. */
export function useCueOptions(): { on: boolean; slow: number } {
  const options = useContext(TableOptionsContext)
  return { on: options.cues ?? EFFECTS_BY_DEFAULT, slow: options.effectsSlow ?? 1 }
}

/**
 * Calls `onFeed` with the feed of every batch the play store applies from now on, until the caller goes; nothing
 * is subscribed while the table draws no timed cues. It only reads the store: a cue never answers, waits for or
 * changes anything the game does, and a batch that comes before the code that words it (`later.ts`) has none.
 */
export function useTurnFeed(onFeed: (feed: Feed) => void): void {
  const { on } = useCueOptions()
  const replay = useContext(TableOptionsContext).replay === true
  const { session } = useGame()
  const name = useSeatNamer()
  const latest = useRef({ onFeed, name })
  useEffect(() => {
    latest.current = { onFeed, name }
  })
  useEffect(() => {
    if (!on) return undefined
    return session.store.subscribe((next, prev) => {
      const feed = feedNow()?.(prev, next, latest.current.name, replay) ?? null
      if (feed !== null) latest.current.onFeed(feed)
    })
  }, [on, replay, session])
}
