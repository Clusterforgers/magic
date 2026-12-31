import { Link } from '@tanstack/react-router'
import { PartyPopperIcon } from 'lucide-react'
import type { ComponentProps } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { buttonVariants } from '@/components/ui/button'
import { BY_HAND } from '@/lib/byHand'
import type { ReadShare } from '@/protocol/generated'

type EmptyMark = ComponentProps<typeof EmptyState>['mark']

/** "Monday, January 4": the day the next share begins, whatever the reader's time zone. */
export function nextDay(next: string): string {
  const day = new Date(`${next}T00:00:00Z`)
  if (Number.isNaN(day.getTime())) return 'next week'
  return day.toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric', timeZone: 'UTC' })
}

/** What the share is and what to do, over its progress. */
export function ShareIntro() {
  return (
    <p className="text-sm text-muted-foreground">
      Much played cards nobody has confirmed yet. Say of each whether the game does what the card says; it may
      have it wrong. Not sure? That counts too: the card goes to someone else and does not come back to you.
    </p>
  )
}

/** The end of a share: thanks, when the next one comes, and the ways on to more. */
export function ShareEnd({ share, done, mark }: { share: ReadShare; done: number; mark: EmptyMark }) {
  return (
    <EmptyState
      icon={PartyPopperIcon}
      mark={mark}
      title={done === 1 ? 'Your card is done. Thank you!' : `Your ${done} cards are done. Thank you!`}
      action={
        <div className="flex flex-wrap justify-center gap-2">
          <Link to="/" className={buttonVariants()}>
            Back to Play
          </Link>
          <Link to="/review" search={{ mine: true }} className={buttonVariants({ variant: 'outline' })}>
            Read cards in your decks
          </Link>
          <Link to="/review" search={{ all: true }} className={buttonVariants({ variant: 'outline' })}>
            Read more cards
          </Link>
        </div>
      }
    >
      {`A card you found right now counts as read for everybody; one you found wrong is ${BY_HAND} until it is fixed. Your next cards come on ${nextDay(share.next)}.`}
    </EmptyState>
  )
}
