import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import { timeSince } from '@/lib/timeSince'
import type { AdminFeedbackApi } from '@/net/adminFeedback'
import type { AccountCardMarks } from '@/protocol/generated'
import { useAnswer } from './PieceRow'
import { ADMIN_KEY, feedbackClient } from './queries'
import { describeFeedbackError } from './words'

const cards = (count: number): string => (count === 1 ? '1 card' : `${count} cards`)

/** What each account's marks do to the cards, and taking all of one account back at once. */
export function CardMarks({ api, now }: { api: AdminFeedbackApi; now: number }) {
  const [asked, setAsked] = useState<AccountCardMarks | null>(null)
  const marks = useQuery(
    { queryKey: [...ADMIN_KEY, 'card-marks'], queryFn: () => api.cardMarks() },
    feedbackClient,
  )
  const back = useAnswer(() => setAsked(null))
  if (marks.isPending) return null
  if (marks.isError) {
    return (
      <p role="alert" className="text-sm text-destructive">
        {describeFeedbackError(marks.error)}
      </p>
    )
  }
  if (marks.data.length === 0) {
    return <p className="text-sm text-muted-foreground">No account has marked a card.</p>
  }
  return (
    <>
      <ul className="divide-y">
        {marks.data.map((account) => (
          <li key={account.account} className="flex flex-wrap items-start gap-x-3 gap-y-2 py-4 first:pt-0">
            <div className="grid min-w-0 flex-1 basis-60 gap-1">
              <p className="font-medium wrap-anywhere">{account.username}</p>
              <p className="text-sm text-muted-foreground">
                {`${cards(account.stopped)} read as wrong, ${cards(account.marked)} marked to fix, ${account.today} today; last ${timeSince(account.last_at, now)}`}
              </p>
              <p className="text-sm break-words">
                {account.cards.join(', ')}
                {account.stopped + account.marked > account.cards.length ? '…' : ''}
              </p>
            </div>
            <Button
              type="button"
              size="sm"
              variant="outline"
              aria-label={`Take back all marks of ${account.username}`}
              onClick={() => setAsked(account)}
            >
              Take back all marks
            </Button>
          </li>
        ))}
      </ul>
      <AlertDialog
        open={asked !== null}
        onOpenChange={(open) => {
          if (open || back.isPending) return
          back.reset()
          setAsked(null)
        }}
      >
        <AlertDialogContent>
          <AlertDialogTitle className="wrap-anywhere">
            {`Take back all marks of ${asked?.username ?? ''}?`}
          </AlertDialogTitle>
          <AlertDialogDescription>
            The cards play as they did before this account marked them, unless somebody else marked them too.
            Their notes are gone for good.
          </AlertDialogDescription>
          {back.isError ? (
            <p role="alert" className="text-sm text-destructive">
              {describeFeedbackError(back.error)}
            </p>
          ) : null}
          <AlertDialogFooter>
            <Button type="button" variant="outline" disabled={back.isPending} onClick={() => setAsked(null)}>
              Keep them
            </Button>
            <Button
              type="button"
              variant="destructive"
              loading={back.isPending}
              onClick={() => {
                if (asked !== null) back.mutate(() => api.takeBackMarks(asked.account))
              }}
            >
              Take back all marks
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
