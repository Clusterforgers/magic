/** Which lines hang in the air as bubbles while the chat is closed: the newest of each speaker, for as long as it reads. */
import { useEffect, useState } from 'react'
import { mySeat } from '@/play/store'
import type { PlayStore } from '@/play/store'
import { isOwnLine } from '@/play/talk'
import type { ChatLine } from '@/play/talk'

/** A line in the air. */
export interface Bubble {
  line: ChatLine
  /** It calls this page's person and stays until the chat is opened. */
  calls: boolean
}

const NONE: readonly Bubble[] = []

/** How long a bubble of `text` stays, in ms: a moment to notice it and time to read. */
export const bubbleMs = (text: string): number => Math.min(9000, 3500 + 50 * text.length)

/** One bubble per speaker. */
export const speakerOf = (line: ChatLine): string => JSON.stringify(line.by?.who ?? line.from)

/**
 * The bubbles of `store` while `on`. A line that comes with the list of a reconnect, one's own and one the table says
 * make none, nor does one `hears` turns down. A call that waits unread has its bubble however it came.
 */
export function useBubbles(
  store: PlayStore,
  on: boolean,
  hears: (line: ChatLine) => boolean,
): readonly Bubble[] {
  const [bubbles, setBubbles] = useState(NONE)
  useEffect(() => {
    if (!on) return undefined
    const timers = new Set<ReturnType<typeof setTimeout>>()
    const call = (line: ChatLine | null): void => {
      if (line === null || !hears(line)) return
      const speaker = speakerOf(line)
      setBubbles((now) => [...now.filter((each) => speakerOf(each.line) !== speaker), { line, calls: true }])
    }
    call(store.getState().chatCalled)
    const stop = store.subscribe((next, prev) => {
      if (next.chatCalled === null && prev.chatCalled !== null)
        setBubbles((now) => (now.some((each) => each.calls) ? now.filter((each) => !each.calls) : now))
      if (next.chatCalled !== prev.chatCalled) call(next.chatCalled)
      const line = next.chat.at(-1)
      // One line more than before, not a whole list.
      if (line === undefined || next.chat === prev.chat || next.chat.at(-2) !== prev.chat.at(-1)) return
      if (line.table === true || isOwnLine(line, { seat: mySeat(next), watcher: next.chatSelf })) return
      if (!hears(line)) return
      if (next.chatCalled === line) return
      const speaker = speakerOf(line)
      setBubbles((now) => [...now.filter((each) => speakerOf(each.line) !== speaker), { line, calls: false }])
      const timer = setTimeout(() => {
        timers.delete(timer)
        setBubbles((now) => now.filter((each) => each.line !== line))
      }, bubbleMs(line.text))
      timers.add(timer)
    })
    return () => {
      stop()
      for (const timer of timers) clearTimeout(timer)
      setBubbles(NONE)
    }
  }, [store, on, hears])
  return bubbles
}
