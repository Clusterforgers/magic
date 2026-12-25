/** The "nothing to do" notes: the engine says a seat has no possible attackers or blockers instead of asking it. */
import { useState } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { PlayState } from '@/play/store'
import type { NothingToDo, Step } from '@/protocol/generated'

/** The newest `NothingToDo` event for this seat and where it sits in the log. */
export interface NothingToDoNote {
  seq: number
  kind: NothingToDo
}

/** Each kind in plain words. */
export const NOTE_TEXT: Record<NothingToDo, string> = {
  Attack: 'You have no creatures that can attack',
  Block: 'You have no creatures that can block',
}

/** Each kind in a few words, for the band's status beside a prompt. */
export const NOTE_SHORT: Record<NothingToDo, string> = {
  Attack: 'No creature can attack',
  Block: 'No creature can block',
}

/** The steps a note speaks for: attacks are declared and blocks follow; outside them the note is stale. */
const NOTE_STEPS: Record<NothingToDo, readonly Step[]> = {
  Attack: ['DeclareAttackers', 'DeclareBlockers'],
  Block: ['DeclareBlockers'],
}

/** The decision a note would contradict: asked to block, "no creatures that can block" is no longer true. */
const ASKED: Record<NothingToDo, 'DeclareAttackers' | 'DeclareBlockers'> = {
  Attack: 'DeclareAttackers',
  Block: 'DeclareBlockers',
}

/**
 * The newest `NothingToDo` for the player at this page since the current turn began, or null, as for a spectator; wrap in `useShallow`. A note shows
 * only in the steps it speaks for and never beside the decision it denies.
 */
export function latestNothingToDo(state: PlayState): NothingToDoNote | null {
  const note = newestNote(state)
  if (note === null) return null
  const step = state.view?.turn.step
  if (step !== undefined && !NOTE_STEPS[note.kind].includes(step)) return null
  const kind = state.pending?.decision.kind
  return kind !== undefined && typeof kind === 'object' && ASKED[note.kind] in kind ? null : note
}

function newestNote(state: PlayState): NothingToDoNote | null {
  if (state.seat === null || state.view?.spectator === true) return null
  for (let index = state.log.length - 1; index >= 0; index -= 1) {
    const entry = state.log[index]
    if (entry === undefined || !('Public' in entry.event)) continue
    const event = entry.event.Public
    if (typeof event === 'string') continue
    if ('TurnBegan' in event) return null
    if ('NothingToDo' in event && event.NothingToDo.player === state.seat) {
      return { seq: entry.seq, kind: event.NothingToDo.kind }
    }
  }
  return null
}

/**
 * The note to show: the newest one of this turn, until the player has been asked something and answered it. The
 * engine usually asks for priority right after saying there is nothing to do, so the note outlasts that question.
 */
export function useNothingToDo(): NothingToDoNote | null {
  const note = usePlay(useShallow(latestNothingToDo))
  return useUntilAnswered(note, note === null ? null : `${note.seq}:${note.kind}`)
}

/** Where the player stands with one note: whether it has been asked something since the note came, and answered it. */
interface Since {
  key: string | null
  asked: boolean
  answered: boolean
}

/** What `since` becomes once the note named `key` is drawn while the player is `deciding` or not. */
function sinceNote(since: Since, key: string | null, deciding: boolean): Since {
  if (key === null) return since
  if (since.key !== key) return { key, asked: deciding, answered: false }
  if (deciding) return since.asked ? since : { ...since, asked: true }
  return since.asked && !since.answered ? { ...since, answered: true } : since
}

/**
 * `note`, named by `key`, until the player has been asked something after it and answered it. Worked out as it draws
 * (a state set in render redraws only this part, before the commit), so the answer that ends a note takes it away in
 * its own commit and not in a second one an effect sets off.
 */
export function useUntilAnswered<T>(note: T | null, key: string | null): T | null {
  const deciding = usePlay((state) => state.pending !== null)
  const [since, setSince] = useState<Since>({ key: null, asked: false, answered: false })
  const next = sinceNote(since, key, deciding)
  if (next !== since) setSince(next)
  return next.key === key && next.answered ? null : note
}
