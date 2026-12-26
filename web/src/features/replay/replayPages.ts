/** A replay's seats loaded page by page: the first page of a seat shows at once, the rest follow in the background. */
import type { Fetch } from '@/net/api'
import { loadReplay } from '@/net/replays'
import type { EventBatch, PlayerId, Replay } from '@/protocol/generated'

/** One seat's replay as far as it has loaded; `steps` grows in place as pages arrive. */
export interface SeatSteps {
  /** The first page's answer: names, result, the asker's seat and the step count. */
  head: Replay
  steps: EventBatch[]
  /** A page after the first did not load; `retry` goes on from it. */
  failed: boolean
}

/** Loads the seats of the replay of one game. */
export interface ReplayPages {
  /** The seat as far as it has loaded, if its first page has. */
  get(seat: PlayerId): SeatSteps | undefined
  /** Takes `first` (the first page of a seat) and loads the seat's other pages. */
  start(first: Replay): void
  /** Loads the first page of `seat` (the rest follows); rejects with a `ReplayError` when it does not load. */
  open(seat: PlayerId): Promise<SeatSteps>
  /** Loads the pages of `seat` again from the one that failed. */
  retry(seat: PlayerId): void
  /** Records `seat` as the one chosen last, so a view that loads after another was chosen is not shown. */
  choose(seat: PlayerId): void
  /** The seat chosen last. */
  chosen(): PlayerId | null
  /** Stops every request; `resume` goes on. */
  stop(): void
  /** Goes on loading every seat after `stop`. */
  resume(): void
}

/** The pages of the replay of `game`; `changed` is called whenever a seat gains steps or fails. */
export function createReplayPages(game: string, fetch: Fetch | undefined, changed: () => void): ReplayPages {
  const seats = new Map<PlayerId, SeatSteps>()
  // The number after the last seat is the table without hands.
  let table: PlayerId | null = null
  const nameOf = (seat: PlayerId) => (seat === table ? 'table' : seat)
  const opening = new Map<PlayerId, Promise<SeatSteps>>()
  let abort = new AbortController()
  let chosen: PlayerId | null = null
  // The signal of the run loading each seat's pages; a run whose signal was aborted is over.
  const running = new Map<PlayerId, AbortSignal>()

  /** Loads the pages of `seat` after those it has, one at a time. */
  async function rest(seat: PlayerId) {
    const known = seats.get(seat)
    const busy = running.get(seat)
    if (known === undefined || (busy !== undefined && !busy.aborted)) return
    const signal = abort.signal
    running.set(seat, signal)
    known.failed = false
    try {
      while (known.steps.length < known.head.total && !signal.aborted) {
        const page = Math.ceil(known.steps.length / known.head.steps.length)
        const next = await loadReplay(game, nameOf(seat), fetch, signal, page)
        if (signal.aborted) return
        if (next.first !== known.steps.length) throw new Error('a page out of order')
        known.steps.push(...next.steps)
        changed()
      }
    } catch {
      if (!signal.aborted) {
        known.failed = true
        changed()
      }
    } finally {
      if (running.get(seat) === signal) running.delete(seat)
    }
  }

  function start(first: Replay) {
    table = first.names.length
    if (seats.has(first.viewer)) return
    seats.set(first.viewer, { head: first, steps: [...first.steps], failed: false })
    void rest(first.viewer)
  }

  return {
    get: (seat) => seats.get(seat),
    start,
    open(seat) {
      const known = seats.get(seat)
      if (known !== undefined) return Promise.resolve(known)
      const pending = opening.get(seat)
      if (pending !== undefined) return pending
      const loading = loadReplay(game, nameOf(seat), fetch, abort.signal).then(
        (first) => {
          opening.delete(seat)
          start(first)
          return seats.get(first.viewer) as SeatSteps
        },
        (error: unknown) => {
          opening.delete(seat)
          throw error
        },
      )
      opening.set(seat, loading)
      return loading
    },
    retry: (seat) => void rest(seat),
    choose: (seat) => {
      chosen = seat
    },
    chosen: () => chosen,
    stop: () => abort.abort(),
    resume() {
      if (!abort.signal.aborted) return
      abort = new AbortController()
      for (const seat of seats.keys()) void rest(seat)
    },
  }
}
