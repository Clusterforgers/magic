/** Where a replay stands and what plays: every step, the highlights or one moment, each at its own pace. */
import { useCallback, useEffect, useMemo, useState } from 'react'
import type { ReplayMoment } from '@/protocol/generated'
import { firstOf, nextOf, stretchesOf, stretchOf } from './highlights'
import type { Stretch } from './highlights'

/** How long each step shows while the whole replay plays at speed 1. */
export const PLAY_STEP_MS = 900

/** The speeds a viewer may choose. */
export const SPEEDS = [0.5, 1, 2, 4] as const
export type Speed = (typeof SPEEDS)[number]

/** What plays: nothing, every step, the moments alone, or one moment. */
export type Show = 'off' | 'all' | 'highlights' | 'moment'

interface Place {
  index: number
  show: Show
  /** The one moment that plays and its stretch. */
  one: { moment: ReplayMoment; stretch: Stretch } | null
}

export interface Playback {
  /** The step wanted; the table shows the last loaded one until it has arrived. */
  index: number
  show: Show
  /** The one moment that plays or was last played, until the viewer goes elsewhere. */
  one: ReplayMoment | null
  speed: Speed
  setSpeed: (speed: Speed) => void
  /** Goes to a step and stops there. */
  go: (step: number) => void
  /** Plays on from here, or stops whatever plays. */
  toggle: () => void
  /** Plays the highlights from here, or from the first when none is left; stops them when they play. */
  toggleHighlights: () => void
  /** Shows one moment, from its lead-in, and stops on it. */
  playMoment: (moment: ReplayMoment) => void
}

interface PlaybackInput {
  /** The last step. */
  last: number
  /** How many steps have loaded. */
  loaded: number
  moments: readonly ReplayMoment[]
  /** The step it opens at. */
  start: number
}

export function usePlayback({ last, loaded, moments, start }: PlaybackInput): Playback {
  const [place, setPlace] = useState<Place>(() => ({
    index: Math.max(0, Math.min(last, Math.trunc(start))),
    show: 'off',
    one: null,
  }))
  const [speed, setSpeed] = useState<Speed>(1)
  const highlights = useMemo(() => stretchesOf(moments, last), [moments, last])
  const { index, one } = place
  // Playing stops by itself at the end of what plays and waits at a step that has not loaded yet.
  const after =
    place.show === 'all'
      ? { to: index < last ? index + 1 : null, after: PLAY_STEP_MS }
      : nextOf(place.show === 'highlights' ? highlights : one === null ? [] : [one.stretch], index)
  const show = after.to === null ? 'off' : place.show
  const next = show === 'off' ? null : after.to
  const waiting = index >= loaded || (next !== null && next >= loaded)
  useEffect(() => {
    if (next === null || waiting) return undefined
    const timer = window.setTimeout(() => setPlace((at) => ({ ...at, index: next })), after.after / speed)
    return () => window.clearTimeout(timer)
  }, [next, waiting, after.after, speed])

  const go = useCallback(
    (step: number) => setPlace({ index: Math.max(0, Math.min(last, step)), show: 'off', one: null }),
    [last],
  )
  const playMoment = useCallback(
    (moment: ReplayMoment) => {
      const stretch = stretchOf(moment, last)
      setPlace({ index: stretch.from, show: 'moment', one: { moment, stretch } })
    },
    [last],
  )
  return {
    index,
    show,
    one: one?.moment ?? null,
    speed,
    setSpeed,
    go,
    toggle: () => setPlace({ index, show: show === 'off' ? 'all' : 'off', one: null }),
    toggleHighlights: () =>
      setPlace(
        show === 'highlights'
          ? { index, show: 'off', one: null }
          : { index: firstOf(highlights, index), show: 'highlights', one: null },
      ),
    playMoment,
  }
}
