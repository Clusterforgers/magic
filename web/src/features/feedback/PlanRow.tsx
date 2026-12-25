import { useQuery } from '@tanstack/react-query'
import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type { AdminFeedbackApi } from '@/net/adminFeedback'
import type { AdminPlan } from '@/protocol/generated'
import { useAnswer } from './PieceRow'
import { ADMIN_KEY, feedbackClient } from './queries'
import { StrangersWords } from './StrangersWords'
import { CHOICE_LABEL, describeFeedbackError, PAGE_LABEL } from './words'

/** What the writers of a plan's pieces said. */
function Said({ plan, api }: { plan: AdminPlan; api: AdminFeedbackApi }) {
  const said = useQuery(
    { queryKey: [...ADMIN_KEY, 'said', plan.id], queryFn: () => api.list({ plan: plan.id }) },
    feedbackClient,
  )
  const back = useAnswer()
  if (said.isPending) return null
  if (said.isError) return <p className="text-sm text-destructive">{describeFeedbackError(said.error)}</p>
  if (said.data.items.length === 0) {
    return <p className="text-sm text-muted-foreground">Its texts are gone; only "Me too" is left.</p>
  }
  return (
    <ul aria-label={`What was said for ${plan.title}`} className="grid min-w-0 gap-3">
      {said.data.items.map((piece) => (
        <li key={piece.id} className="grid min-w-0 justify-items-start gap-1">
          <StrangersWords first={piece.first} second={piece.second} />
          <p className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
            <span className="wrap-anywhere">{piece.username}</span>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => back.mutate(() => api.reopen(piece.id))}
            >
              Not this: back to New
            </Button>
          </p>
        </li>
      ))}
      {back.isError ? (
        <li role="alert" className="text-sm text-destructive">
          {describeFeedbackError(back.error)}
        </li>
      ) : null}
    </ul>
  )
}

/** One plan: its title, how many accounts said it, their words, and "Done" with the version. */
export function PlanRow({
  plan,
  api,
  version,
  onAnswered,
}: {
  plan: AdminPlan
  api: AdminFeedbackApi
  /** The version the server runs, which "Done" suggests. */
  version: string
  onAnswered: () => void
}) {
  const [shown, setShown] = useState(false)
  const [finishing, setFinishing] = useState(false)
  const [holds, setHolds] = useState(version)
  const answer = useAnswer(onAnswered)
  const field = useId()
  return (
    <li data-slot="feedback-plan" className="grid min-w-0 gap-3 py-4 first:pt-0 last:pb-0">
      <div className="grid min-w-0 gap-1">
        <h3 className="text-base font-medium wrap-anywhere">{plan.title}</h3>
        <p className="text-sm text-muted-foreground">
          {[
            plan.count === 1 ? '1 player said it' : `${plan.count} players said it`,
            CHOICE_LABEL[plan.kind],
            plan.page === null ? null : PAGE_LABEL[plan.page],
            plan.done_in === null ? null : `done in ${plan.done_in}`,
          ]
            .filter((part) => part !== null)
            .join(' · ')}
        </p>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {plan.done_in !== null ? (
          <Button
            type="button"
            size="sm"
            variant="outline"
            loading={answer.isPending}
            onClick={() => answer.mutate(() => api.done(plan.id, null))}
          >
            Not done yet
          </Button>
        ) : finishing ? (
          <form
            className="flex flex-wrap items-center gap-2"
            onSubmit={(event) => {
              event.preventDefault()
              if (holds.trim() !== '') answer.mutate(() => api.done(plan.id, holds.trim()))
            }}
          >
            <label htmlFor={field} className="text-sm">
              In version
            </label>
            <Input
              id={field}
              value={holds}
              maxLength={32}
              autoComplete="off"
              className="w-32"
              onChange={(event) => setHolds(event.target.value)}
            />
            <Button type="submit" size="sm" loading={answer.isPending}>
              Done
            </Button>
            <Button type="button" size="sm" variant="ghost" onClick={() => setFinishing(false)}>
              Cancel
            </Button>
          </form>
        ) : (
          <Button type="button" size="sm" variant="outline" onClick={() => setFinishing(true)}>
            Done…
          </Button>
        )}
        <Button
          type="button"
          size="sm"
          variant="ghost"
          aria-expanded={shown}
          onClick={() => setShown((now) => !now)}
        >
          What they said
        </Button>
      </div>
      {shown ? <Said plan={plan} api={api} /> : null}
      {answer.isError ? (
        <p role="alert" className="text-sm text-destructive">
          {describeFeedbackError(answer.error)}
        </p>
      ) : null}
    </li>
  )
}
