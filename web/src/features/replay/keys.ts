/** The keys of a replay (`docs/web.md`, Replays): what each does and the words the help says about it. */
import { useEffect, useRef } from 'react'
import { isFocusFree } from '@/features/table/prompt/usePrimaryKey'

export type ReplayKey =
  | 'play'
  | 'forward'
  | 'back'
  | 'nextTurn'
  | 'lastTurn'
  | 'first'
  | 'last'
  | 'highlights'
  | 'nextMoment'
  | 'lastMoment'
  | 'faster'
  | 'slower'
  | 'card'

/** The rows of the help: the caps and what they do. */
export const REPLAY_KEYS: readonly { caps: readonly string[]; words: string }[] = [
  { caps: ['Space'], words: 'Play or pause' },
  { caps: ['←', '→'], words: 'One step back or forward' },
  { caps: ['Shift ←', 'Shift →'], words: 'One turn back or forward' },
  { caps: ['Home', 'End'], words: 'The first or the last step' },
  { caps: ['H'], words: 'Play the highlights' },
  { caps: ['P', 'N'], words: 'The moment before or after' },
  { caps: ['−', '+'], words: 'Slower or faster' },
  { caps: ['C'], words: 'Next action of the card you look at' },
]

const PLAIN: Readonly<Record<string, ReplayKey>> = {
  ' ': 'play',
  ArrowRight: 'forward',
  ArrowLeft: 'back',
  Home: 'first',
  End: 'last',
  h: 'highlights',
  n: 'nextMoment',
  p: 'lastMoment',
  '+': 'faster',
  '=': 'faster',
  '-': 'slower',
  c: 'card',
}

/** What a key press asks of the replay; null for any other key and for one with Ctrl, Alt or Meta. */
export function replayKeyOf(
  event: Pick<KeyboardEvent, 'key' | 'shiftKey' | 'altKey' | 'ctrlKey' | 'metaKey'>,
): ReplayKey | null {
  if (event.altKey || event.ctrlKey || event.metaKey) return null
  if (event.shiftKey) {
    if (event.key === 'ArrowRight') return 'nextTurn'
    if (event.key === 'ArrowLeft') return 'lastTurn'
    if (event.key !== '+') return null
  }
  return PLAIN[event.key.length === 1 ? event.key.toLowerCase() : event.key] ?? null
}

const TYPES = 'input:not([type="range"]), textarea, select, [contenteditable], [role="menu"], [role="dialog"]'

/** Whether the replay may take `key` while `target` has the keyboard. */
function mayTake(key: ReplayKey, event: KeyboardEvent): boolean {
  const { target } = event
  if (isFocusFree(target)) return true
  if (!(target instanceof Element) || target.closest(TYPES) !== null) return false
  // Letters mean nothing to a button or a card; Space presses it, and arrows walk the cards or move the slider.
  if (event.key === ' ') return false
  const arrows = key === 'forward' || key === 'back' || key === 'first' || key === 'last'
  return !arrows || target.closest('[data-replay-part]:not(input)') !== null
}

/** Calls `act` for the keys of the replay, before the table's own arrows see them. */
export function useReplayKeys(act: (key: ReplayKey) => void): void {
  const latest = useRef(act)
  useEffect(() => {
    latest.current = act
  })
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      const key = replayKeyOf(event)
      if (event.defaultPrevented || key === null || !mayTake(key, event)) return
      if (event.repeat && key !== 'forward' && key !== 'back' && key !== 'nextTurn' && key !== 'lastTurn')
        return
      event.preventDefault()
      event.stopPropagation()
      latest.current(key)
    }
    document.addEventListener('keydown', onKeyDown, true)
    return () => document.removeEventListener('keydown', onKeyDown, true)
  }, [])
}
