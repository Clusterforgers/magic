/** What happened since the viewer last chose with the table in view: what cost them something since is news. */
import { createStore, useStore } from 'zustand'
import type { StoreApi } from 'zustand'
import { useGame } from '@/features/game/gameContext'
import type { LogEntry, PlayState, PlayStore } from '@/play/store'

/** The news of one game. */
export interface News {
  /** The last line of the log as the last question over an empty stack that has ended was asked. */
  after: number
  /** The lines since that `happenedSince` reads, and those of the log before them, which say whose a spell is. */
  log: readonly LogEntry[]
}

/** The events `happenedSince` reads. */
const READ = new Set([
  'SpellCast',
  'AbilityPutOnStack',
  'ResolutionBegan',
  'ResolutionEnded',
  'StepBegan',
  'ZoneChanged',
  'CreatureDied',
  'DamageDealt',
  'LifeLost',
  'LifeGained',
])

const isRead = ({ event }: LogEntry): boolean =>
  'Public' in event &&
  typeof event.Public !== 'string' &&
  Object.keys(event.Public).some((key) => READ.has(key))

const tail = (log: readonly LogEntry[]): number => log.at(-1)?.seq ?? -1

/** The lines of `log` after `seq`, read from its end: a batch is a small part of it. */
function since(log: readonly LogEntry[], seq: number): readonly LogEntry[] {
  let from = log.length
  while (from > 0 && (log[from - 1]?.seq ?? seq) > seq) from -= 1
  return log.slice(from)
}

const games = new WeakMap<PlayStore, StoreApi<News>>()

/**
 * The news of one game. An answer over a spell does not end it, for the note then holds the stack's words and may have
 * had no room for what happened. The log of the page holds its newest lines only (`LOG_LIMIT`) and a long turn is
 * longer, so the lines that count are kept here until the next question ends.
 */
export function newsOf(play: PlayStore): StoreApi<News> {
  const known = games.get(play)
  if (known !== undefined) return known
  const now = play.getState()
  const news = createStore<News>(() => ({ after: tail(now.log), log: now.log.filter(isRead) }))
  games.set(play, news)
  const empty = (state: PlayState): boolean => (state.view?.stack.count ?? 0) === 0
  let read = tail(now.log)
  // The line the log ended with as the open question was asked, while that is over an empty stack.
  let asked = now.pending !== null && empty(now) ? read : null
  play.subscribe((next, prev) => {
    if (next.log !== prev.log) {
      const end = tail(next.log)
      // A step taken back or a new snapshot makes the log anew.
      const { after, log } = news.getState()
      if (end < read) news.setState({ after, log: next.log.filter(isRead) })
      else {
        const more = since(next.log, read).filter(isRead)
        if (more.length > 0) news.setState({ after, log: [...log, ...more] })
      }
      read = end
    }
    if (next.pending?.id === prev.pending?.id) return
    if (asked !== null) news.setState({ after: asked, log: next.log.filter(isRead) })
    asked = next.pending !== null && empty(next) ? tail(next.log) : null
  })
  return news
}

/** The news of the game around the caller (`newsOf`). */
export function useNews(): News {
  const { session } = useGame()
  return useStore(newsOf(session.store))
}
