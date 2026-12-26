/** The words for who watches a player's game. */
import type { PlayerId, WatcherView } from '@/protocol/generated'

/** The watchers who may sit beside a player, so may see a hand. */
export const mayLook = (watchers: readonly WatcherView[]): WatcherView[] =>
  watchers.filter((watcher) => watcher.table_only !== true)

/** Who they are for the notice: "Gina", "Gina and Hal", "Gina and 2 more". */
export function whoWatches(watchers: readonly WatcherView[]): string {
  const [first, second] = watchers
  if (first === undefined) return ''
  if (second === undefined) return first.name
  return watchers.length === 2
    ? `${first.name} and ${second.name}`
    : `${first.name} and ${watchers.length - 1} more`
}

/** From where one of them watches, as the player `seat` reads it. */
export function whereWatches(
  watcher: WatcherView,
  seat: PlayerId | null,
  name: (seat: PlayerId) => string,
): string {
  if (watcher.table_only === true) return 'the table only, had a seat here'
  if (watcher.side === undefined) return 'the table'
  return watcher.side === seat ? 'your side' : `${name(watcher.side)}'s side`
}

/** "1 person is watching" or "3 people are watching". */
export const watchingText = (count: number): string =>
  count === 1 ? '1 person is watching' : `${count} people are watching`
