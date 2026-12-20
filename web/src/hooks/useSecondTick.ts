import { useSyncExternalStore } from 'react'

/** How often the shared ticker fires, in milliseconds. */
export const TICK_MS = 1000

const listeners = new Set<() => void>()
let timer: ReturnType<typeof setInterval> | null = null
let now = 0

function subscribe(onTick: () => void): () => void {
  listeners.add(onTick)
  if (timer === null) {
    now = Date.now()
    timer = setInterval(() => {
      now = Date.now()
      for (const listener of listeners) listener()
    }, TICK_MS)
  }
  return () => {
    listeners.delete(onTick)
    if (listeners.size === 0 && timer !== null) {
      clearInterval(timer)
      timer = null
    }
  }
}

const idle = (): (() => void) => () => undefined

let idleNow: number | null = null

// Without a running timer the time is read once per task: React reads twice in one render and takes two values for
// a render loop, and on a busy machine two reads in a row may fall in two seconds. A promise ends the read, as fake
// timers in tests hold queueMicrotask.
const snapshot = (): number => {
  if (timer !== null) return now
  if (idleNow === null) {
    idleNow = Math.floor(Date.now() / TICK_MS) * TICK_MS
    void Promise.resolve().then(() => {
      idleNow = null
    })
  }
  return idleNow
}

/**
 * The wall time (`Date.now()`), refreshed once a second while `on`: every caller shares one interval, which runs only
 * while some caller is on. Off, it does not re-render.
 */
export function useSecondTick(on: boolean): number {
  return useSyncExternalStore(on ? subscribe : idle, snapshot, snapshot)
}
