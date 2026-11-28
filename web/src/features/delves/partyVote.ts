/** The open party vote as the run page reads it (`docs/delves.md`, Party votes): each hero's vote, the tie rule and the clock. */
import type { Ballot, Run } from '@/protocol/generated'
import { torchOf } from './model'

/** The content generation from which risky relics and party events are party votes (`PARTY_VOTES_FROM`). */
export const PARTY_VOTES_FROM = 21

/** The choice of a relic vote that takes the relic, and the one that refuses it. */
export const TAKE = 0
export const REFUSE = 1

/** One hero's part in the party vote: a choice, an abstention or still to vote. */
export type PartyVote =
  | { hero: number; name: string; state: 'voted'; choice: number }
  | { hero: number; name: string; state: 'abstained' | 'pending' }

/** Each hero's part in `ballot`, in party order. */
export function partyVotes(run: Run, ballot: Ballot): PartyVote[] {
  return run.heroes.map((h, hero) => {
    const vote = ballot.votes[hero]
    if (vote === undefined) return { hero, name: h.name, state: 'pending' }
    if (vote === null) return { hero, name: h.name, state: 'abstained' }
    return { hero, name: h.name, state: 'voted', choice: vote }
  })
}

/** The tie rule in one sentence: the safe choice first, then the torch bearer. */
export function tieRule(run: Run, ballot: Ballot): string {
  const torch = run.heroes[torchOf(run)]?.name
  const safe =
    'Relic' in ballot.subject
      ? 'refuses the relic'
      : `keeps “${ballot.choices[ballot.safe] ?? 'the free option'}”`
  const then = torch === undefined ? '' : `, else goes to the torch bearer, ${torch}`
  return `Most votes win. A tie ${safe}${then}. Whoever has not voted when time runs out abstains.`
}

/** Seconds as a clock: "1:05", "0:09". */
export function clockWords(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
}

/** Whether `hero` is the one asking the party for a risky relic. */
export function asks(ballot: Ballot | undefined, hero: number | undefined): boolean {
  return ballot !== undefined && 'Relic' in ballot.subject && ballot.subject.Relic.hero === hero
}

/** Whether the party votes on the event `event`. */
export function votesOn(ballot: Ballot | undefined, event: string): boolean {
  return ballot !== undefined && 'Event' in ballot.subject && ballot.subject.Event.event === event
}
