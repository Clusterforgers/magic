import { useMutation, useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { Loading } from '@/components/Loading'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { timeSince } from '@/lib/timeSince'
import type { FeedbackApi } from '@/net/feedback'
import type { FeedbackState, MyFeedback } from '@/protocol/generated'
import { feedbackClient, mineKey, plannedKey } from './queries'
import { CHOICE_LABEL, describeFeedbackError, STATE_LABEL } from './words'

const BADGE: Record<FeedbackState, 'outline' | 'secondary' | 'default'> = {
  new: 'outline',
  planned: 'secondary',
  not_now: 'outline',
  done: 'default',
}

/** What became of a piece, in the admin's words. */
function outcome(item: MyFeedback): string | null {
  if (item.state === 'not_now') return item.reason
  if (item.state === 'done') return item.done_in === null ? item.title : `${item.title}. In ${item.done_in}.`
  return item.title
}

function Piece({ item, api, account }: { item: MyFeedback; api: FeedbackApi; account: string }) {
  const [asking, setAsking] = useState(false)
  const [now] = useState(() => Date.now())
  const back = useMutation(
    {
      mutationFn: () => (item.me_too ? api.meToo(item.id, false) : api.takeBack(item.id)),
      onSuccess: () =>
        Promise.all([
          feedbackClient.invalidateQueries({ queryKey: mineKey(account) }),
          feedbackClient.invalidateQueries({ queryKey: plannedKey(account) }),
        ]),
    },
    feedbackClient,
  )
  const became = outcome(item)
  return (
    <li className="grid gap-1.5 py-3">
      <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
        <Badge variant={BADGE[item.state]}>{STATE_LABEL[item.state]}</Badge>
        {item.me_too ? 'Me too' : CHOICE_LABEL[item.kind]} · {timeSince(item.created_at, now)}
      </p>
      {item.first === '' ? null : (
        <p dir="auto" className="text-sm wrap-anywhere whitespace-pre-wrap">
          {item.first}
        </p>
      )}
      {item.second === '' ? null : (
        <p dir="auto" className="text-sm wrap-anywhere whitespace-pre-wrap text-muted-foreground">
          {item.second}
        </p>
      )}
      {became === null ? null : (
        <p className="border-l-2 border-primary pl-2 text-sm break-words">{became}</p>
      )}
      {back.isError ? (
        <p role="alert" className="text-sm text-destructive">
          {describeFeedbackError(back.error)}
        </p>
      ) : null}
      {item.state === 'done' ? null : asking ? (
        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            size="sm"
            variant="destructive"
            loading={back.isPending}
            onClick={() => back.mutate()}
          >
            {item.me_too ? 'Take back' : 'Delete it for good'}
          </Button>
          <Button type="button" size="sm" variant="ghost" onClick={() => setAsking(false)}>
            Keep it
          </Button>
        </div>
      ) : (
        <Button
          type="button"
          size="sm"
          variant="ghost"
          className="-ml-3 justify-self-start text-muted-foreground"
          onClick={() => setAsking(true)}
        >
          Take back
        </Button>
      )}
    </li>
  )
}

/** The writer's own list: what they sent or joined, newest first, and what became of each. */
export function YourFeedback({ account, api }: { account: string; api: FeedbackApi }) {
  const mine = useQuery(
    { queryKey: mineKey(account), queryFn: () => api.mine(), refetchOnMount: 'always' },
    feedbackClient,
  )
  if (mine.isPending) {
    return (
      <Loading label="Loading your feedback…">
        <div className="h-24" />
      </Loading>
    )
  }
  if (mine.isError) {
    return (
      <div role="alert" className="grid justify-items-start gap-2">
        <p className="text-sm text-destructive">{describeFeedbackError(mine.error)}</p>
        <Button type="button" variant="outline" size="sm" onClick={() => void mine.refetch()}>
          Try again
        </Button>
      </div>
    )
  }
  const { items } = mine.data
  if (items.length === 0) {
    return (
      <p className="text-sm text-muted-foreground">Nothing yet. What you send stands here with its answer.</p>
    )
  }
  return (
    <ul aria-label="Your feedback" className="-my-3 divide-y">
      {items.map((item) => (
        <Piece key={item.id} item={item} api={api} account={account} />
      ))}
    </ul>
  )
}
