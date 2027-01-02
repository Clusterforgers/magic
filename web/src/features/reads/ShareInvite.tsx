import { Link } from '@tanstack/react-router'
import { BookOpenIcon, XIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { ReadsApi } from '@/net/reads'
import { useInvitation } from './useShare'

/** "Check 10 cards: do they play right?": what the invitation asks, and how long it takes in cards. */
export function inviteWords(cards: number): string {
  return cards === 1 ? 'Check 1 card: does it play right?' : `Check ${cards} cards: do they play right?`
}

interface ShareInviteProps {
  /** The share endpoints; the shared client unless a test brings its own. */
  api?: Pick<ReadsApi, 'share' | 'putShareAway'>
  /** What stands in its place while there is no share to read; nothing does once the reader put the invitation away. */
  instead?: ReactNode
  className?: string
}

/**
 * The one invitation to the reader's share of the week (docs/web.md, Reviewing cards): a line that opens it and a button
 * that puts it away until the next share. Nothing for a guest, once the share is done and while no card waits.
 */
export function ShareInvite({ api, instead = null, className }: ShareInviteProps) {
  const { invitation, putAway } = useInvitation(api)
  if (invitation === null) return instead
  if (invitation.kind === 'away') return null
  return (
    <p
      data-slot="share-invite"
      className={cn('flex w-fit max-w-full items-center gap-1 text-sm text-muted-foreground', className)}
    >
      <Link
        to="/review"
        className="inline-flex min-h-8 min-w-0 items-center gap-2 underline-offset-4 hover:text-foreground hover:underline"
      >
        <BookOpenIcon aria-hidden="true" className="size-4 shrink-0 text-support-read" />
        {inviteWords(invitation.cards)}
      </Link>
      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        className="text-muted-foreground"
        aria-label="Put away until next week"
        title="Put away until next week"
        onClick={putAway}
      >
        <XIcon aria-hidden="true" />
      </Button>
    </p>
  )
}
