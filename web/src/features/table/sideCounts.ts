/** Pure counts for the side area's tabs: what has been written since the reader last looked, and how a count is worded. */
import type { ChatLine } from '@/play/talk'
import { isOwnLine } from '@/play/talk'
import type { ChatSelf } from '@/play/talk'
import { DEFAULT_TALK, hearsPerson } from '@/play/talkPrefs'
import type { TalkPrefs } from '@/play/talkPrefs'

/** The tabs of the side area. */
export type SideTab = 'commands' | 'log' | 'chat' | 'stack'

/** The most a tab's count shows; beyond it the badge says "99+". */
export const COUNT_CAP = 99

/** The words of a count on a tab: the number, or "99+". */
export function countLabel(count: number): string {
  return count > COUNT_CAP ? `${COUNT_CAP}+` : String(count)
}

/** How many lines others said and this browser shows (`prefs`) after `seen` (the last line read; null when none was); all of them if `seen` has left the buffer. */
export function unreadChat(
  chat: readonly ChatLine[],
  seen: ChatLine | null,
  self: ChatSelf,
  prefs: TalkPrefs = DEFAULT_TALK,
): number {
  const from = seen === null ? 0 : chat.lastIndexOf(seen) + 1
  let count = 0
  for (let at = from; at < chat.length; at += 1) {
    const line = chat[at]
    if (line !== undefined && !isOwnLine(line, self) && hearsPerson(prefs, line.by)) count += 1
  }
  return count
}
