/**
 * The open party vote every hero sees above the room's offers: a risky relic one hero asks to take, in its frame with
 * the Dangerous mark, or a party event's options as in its scene; each hero's vote, the clock and the tie rule.
 */
import { CheckIcon, FlameIcon, HourglassIcon, MinusIcon, UsersIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { DelveAction, DelveContent, DelveView } from '@/protocol/generated'
import { CustomCardFrame } from './CustomCardFrame'
import { EventScene } from './EventScene'
import { heroFacts } from './eventEffects'
import { customCard, torchOf } from './model'
import { clockWords, partyVotes, REFUSE, TAKE, tieRule } from './partyVote'

/** Seconds left, counting down between the server's frames from the last one's figure. */
function useCountdown(seconds: number | undefined, key: number): number | undefined {
  // The seconds passed since the figure of this frame and vote; a new frame or vote starts from zero.
  const [passed, setPassed] = useState({ seconds, key, elapsed: 0 })
  useEffect(() => {
    if (seconds === undefined) return
    const started = Date.now()
    const timer = setInterval(() => {
      setPassed({ seconds, key, elapsed: Math.floor((Date.now() - started) / 1000) })
    }, 1000)
    return () => clearInterval(timer)
  }, [seconds, key])
  if (seconds === undefined) return undefined
  const elapsed = passed.seconds === seconds && passed.key === key ? passed.elapsed : 0
  return Math.max(0, seconds - elapsed)
}

/** The party vote; nothing while none is open. */
export function BallotPanel({
  view,
  content,
  act,
  busy,
}: {
  view: DelveView
  content: DelveContent
  act: (action: DelveAction) => void
  busy: boolean
}) {
  const run = view.run
  const ballot = run.ballot
  const left = useCountdown(view.ballot_seconds, ballot?.number ?? 0)
  if (ballot === undefined) return null
  const me = view.me
  const mine = me === undefined ? undefined : ballot.votes[me]
  const voter = me !== undefined
  const vote = (choice: number | undefined) =>
    act(choice === undefined ? { kind: 'ballot' } : { kind: 'ballot', choice })
  const torch = torchOf(run)
  const subject = ballot.subject
  const relicVote = 'Relic' in subject ? subject.Relic : null
  const eventId = 'Event' in subject ? subject.Event.event : null
  const event = content.events.find((e) => e.id === eventId)
  const asker = relicVote ? run.heroes[relicVote.hero]?.name : undefined
  const relic = relicVote ? customCard(content, relicVote.relic) : null
  const title = relic ? `${asker ?? 'A hero'} asks to take ${relic.name}` : (event?.title ?? 'An event')
  const labelOf = (choice: number) => ballot.choices[choice] ?? `Choice ${choice + 1}`
  return (
    <section
      aria-labelledby="ballot-title"
      data-slot="ballot"
      className="grid gap-4 rounded-xl border-2 border-relic bg-delve-stone p-4 shadow-e2"
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="grid gap-1">
          <p className="flex items-center gap-2 text-xs font-semibold tracking-wide text-muted-foreground uppercase">
            <UsersIcon aria-hidden="true" className="size-4 text-delve" />
            Party vote
          </p>
          <h2 id="ballot-title" className="text-lg font-semibold">
            {title}
          </h2>
        </div>
        {left === undefined ? null : (
          <p
            role="timer"
            aria-label={`${clockWords(left)} left to vote`}
            className={cn(
              'inline-flex min-h-11 items-center gap-1 rounded-full border bg-surface px-3 text-sm font-semibold tabular-nums',
              left <= 10 && 'border-destructive text-destructive',
            )}
          >
            <HourglassIcon aria-hidden="true" className="size-4" />
            {clockWords(left)}
          </p>
        )}
      </div>
      <p className="text-sm text-muted-foreground">{tieRule(run, ballot)}</p>
      {relic ? (
        <div className="grid gap-3 sm:grid-cols-[auto_minmax(0,1fr)] sm:items-start">
          <CustomCardFrame card={relic} />
          <div className="grid gap-3">
            <p className="text-sm">
              <strong className="text-destructive">Dangerous:</strong> its effect helps the boss too. The
              party decides whether {asker ?? 'the hero'} takes it.
            </p>
            <div className="grid gap-2 sm:grid-cols-2">
              {[TAKE, REFUSE].map((choice) => (
                <Button
                  key={choice}
                  aria-pressed={mine === choice}
                  variant={choice === TAKE ? 'destructive' : 'outline'}
                  className={cn(
                    'min-h-11',
                    mine === choice && 'ring-2 ring-delve ring-offset-2 ring-offset-delve-stone',
                  )}
                  disabled={busy || !voter}
                  onClick={() => vote(choice)}
                >
                  {labelOf(choice)}
                  {mine === choice ? <CheckIcon aria-label="your vote" className="size-4" /> : null}
                </Button>
              ))}
            </div>
          </div>
        </div>
      ) : (
        <EventScene
          event={event}
          hero={me !== undefined && run.heroes[me] ? heroFacts(run.heroes[me]) : { gold: 0, life: 0 }}
          busy={busy || !voter}
          party={{ chosen: mine, shut: ballot.shut }}
          onPick={(choice) => vote(choice)}
        />
      )}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <ul aria-label="Party votes" className="flex flex-wrap gap-2">
          {partyVotes(run, ballot).map((part) => (
            <li
              key={part.hero}
              data-ballot={part.state}
              className={cn(
                'inline-flex items-center gap-2 rounded-full border bg-surface px-3 py-1 text-sm',
                part.state === 'pending' && 'border-dashed',
              )}
            >
              {part.state === 'pending' ? (
                <HourglassIcon aria-hidden="true" className="size-4 text-muted-foreground" />
              ) : part.state === 'abstained' ? (
                <MinusIcon aria-hidden="true" className="size-4 text-muted-foreground" />
              ) : (
                <CheckIcon aria-hidden="true" className="size-4 text-success" />
              )}
              <span className="font-medium">
                {part.name}
                {part.hero === me ? ' (you)' : ''}
              </span>
              {torch === part.hero ? (
                <FlameIcon aria-label="torch bearer" className="size-3.5 text-delve" />
              ) : null}
              <span className="text-muted-foreground">
                {part.state === 'voted'
                  ? labelOf(part.choice).toLowerCase()
                  : part.state === 'abstained'
                    ? 'abstains'
                    : 'still choosing'}
              </span>
            </li>
          ))}
        </ul>
        {voter ? (
          <Button
            variant="ghost"
            className="min-h-11"
            aria-pressed={mine === null}
            disabled={busy}
            onClick={() => vote(undefined)}
          >
            Abstain
          </Button>
        ) : null}
      </div>
    </section>
  )
}
