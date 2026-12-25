import { useMutation } from '@tanstack/react-query'
import { EllipsisVerticalIcon, EyeIcon } from 'lucide-react'
import { useEffect, useId, useRef, useState } from 'react'
import { Pill } from '@/components/Pill'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { STEP_LABEL } from '@/features/table/turnText'
import { timeSince } from '@/lib/timeSince'
import type { AdminFeedbackApi } from '@/net/adminFeedback'
import type { AdminFeedback, AdminPlan, FeedbackReview } from '@/protocol/generated'
import { alike } from './alike'
import { ADMIN_KEY, feedbackClient } from './queries'
import { StrangersWords } from './StrangersWords'
import { CHOICE_LABEL, describeFeedbackError, MARK_LABEL, PAGE_LABEL } from './words'

/** Most characters of a planned title (`MAX_FEEDBACK_TITLE_CHARS` of `mtg_protocol::rest`). */
const MAX_TITLE_CHARS = 100
/** Most characters of a reason (`MAX_FEEDBACK_REASON_CHARS`). */
const MAX_REASON_CHARS = 200

/** The answers a "Not now" often has; a press sends one. */
export const REASONS = [
  'It already works: look under Learn.',
  'We could not find it again. Tell us what you did just before.',
  'A good idea, but other things come first.',
  'The rules of Magic ask for it.',
] as const

/** Runs one of the admin's calls, then loads the page's lists again. */
export function useAnswer(onDone?: () => void) {
  return useMutation(
    {
      mutationFn: (call: () => Promise<void>) => call(),
      onSuccess: async () => {
        await feedbackClient.invalidateQueries({ queryKey: ADMIN_KEY })
        onDone?.()
      },
    },
    feedbackClient,
  )
}

/** What the page added, in one line. */
function about(piece: AdminFeedback): string[] {
  return [
    piece.page === null ? null : PAGE_LABEL[piece.page],
    piece.turn === null
      ? null
      : `turn ${piece.turn}${piece.step === null ? '' : `, ${STEP_LABEL[piece.step].toLowerCase()}`}`,
    piece.version,
    piece.width === null || piece.height === null ? null : `${piece.width}\u00a0×\u00a0${piece.height}`,
  ].filter((part) => part !== null)
}

type Answer = 'plan' | 'not_now' | null

/** Planning a piece: what is planned already and looks alike, or a new title in the admin's own words. */
function PlanForm({
  piece,
  plans,
  busy,
  onPlan,
}: {
  piece: AdminFeedback
  plans: readonly AdminPlan[]
  busy: boolean
  onPlan: (to: { plan: string } | { title: string }) => void
}) {
  const [title, setTitle] = useState('')
  const field = useId()
  const input = useRef<HTMLInputElement>(null)
  useEffect(() => input.current?.focus(), [])
  const open = plans.filter((plan) => plan.done_in === null)
  const close = alike(
    `${piece.first} ${piece.second}`,
    open.map((plan) => ({ ...plan, mine: false })),
  )
  const others = open.filter((plan) => !close.some(({ id }) => id === plan.id))
  return (
    <div className="grid gap-3 rounded-lg bg-muted/50 p-3">
      <form
        className="grid gap-1"
        onSubmit={(event) => {
          event.preventDefault()
          if (title.trim().length >= 3 && !busy) onPlan({ title: title.trim() })
        }}
      >
        <label htmlFor={field} className="text-sm font-medium">
          Title in your own words
        </label>
        <div className="flex gap-2">
          <Input
            id={field}
            ref={input}
            value={title}
            maxLength={MAX_TITLE_CHARS}
            autoComplete="off"
            onChange={(event) => setTitle(event.target.value)}
          />
          <Button type="submit" aria-disabled={title.trim().length < 3} loading={busy}>
            Plan
          </Button>
        </div>
        <p className="text-xs text-muted-foreground">Players see it and work starts from it alone.</p>
      </form>
      {open.length === 0 ? null : (
        <div role="group" aria-label="Already planned" className="flex min-w-0 flex-wrap items-center gap-2">
          <span className="text-sm text-muted-foreground">Or it is already planned:</span>
          {close.map((plan) => (
            <Button
              key={plan.id}
              type="button"
              variant="outline"
              size="sm"
              className="h-auto min-h-8 max-w-full text-left whitespace-normal"
              disabled={busy}
              onClick={() => onPlan({ plan: plan.id })}
            >
              {plan.title}
            </Button>
          ))}
          {others.length === 0 ? null : (
            <NativeSelect
              size="sm"
              aria-label="Another plan"
              className="max-w-full"
              value=""
              disabled={busy}
              onChange={(event) => onPlan({ plan: event.target.value })}
            >
              <NativeSelectOption value="" disabled>
                Choose…
              </NativeSelectOption>
              {others.map((plan) => (
                <NativeSelectOption key={plan.id} value={plan.id}>
                  {plan.title}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          )}
        </div>
      )}
    </div>
  )
}

/** "Not now": a ready reason in one press, or one of the admin's own. */
function NotNowForm({ busy, onReason }: { busy: boolean; onReason: (reason: string) => void }) {
  const [reason, setReason] = useState('')
  const field = useId()
  const input = useRef<HTMLInputElement>(null)
  useEffect(() => input.current?.focus(), [])
  return (
    <div className="grid gap-3 rounded-lg bg-muted/50 p-3">
      <form
        className="grid gap-1"
        onSubmit={(event) => {
          event.preventDefault()
          if (reason.trim() !== '' && !busy) onReason(reason.trim())
        }}
      >
        <label htmlFor={field} className="text-sm font-medium">
          Why not now? The writer reads it.
        </label>
        <div className="flex gap-2">
          <Input
            id={field}
            ref={input}
            value={reason}
            maxLength={MAX_REASON_CHARS}
            autoComplete="off"
            onChange={(event) => setReason(event.target.value)}
          />
          <Button type="submit" aria-disabled={reason.trim() === ''} loading={busy}>
            Answer
          </Button>
        </div>
      </form>
      <div role="group" aria-label="Ready answers" className="flex flex-wrap gap-2">
        {REASONS.map((ready) => (
          <Button
            key={ready}
            type="button"
            variant="outline"
            size="sm"
            className="h-auto min-h-8 max-w-full py-1 text-left whitespace-normal"
            disabled={busy}
            onClick={() => onReason(ready)}
          >
            {ready}
          </Button>
        ))}
      </div>
    </div>
  )
}

/** One piece as the admin reads it: whose, where, the words, why to look closer, and the answers. */
export function PieceRow({
  piece,
  api,
  plans,
  review,
  now,
  onAnswered,
}: {
  piece: AdminFeedback
  api: AdminFeedbackApi
  plans: readonly AdminPlan[]
  review: FeedbackReview
  now: number
  /** The piece left this list. */
  onAnswered: () => void
}) {
  const [answering, setAnswering] = useState<Answer>(null)
  const answer = useAnswer(onAnswered)
  const account = useAnswer()
  const problem = answer.error ?? account.error
  const toggle = (which: Answer): void => {
    answer.reset()
    setAnswering((now) => (now === which ? null : which))
  }
  return (
    <li data-slot="feedback-piece" className="grid min-w-0 gap-3 py-4 first:pt-0 last:pb-0">
      <div className="flex min-w-0 items-start justify-between gap-2">
        <div className="grid min-w-0 gap-1">
          <p className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-sm">
            <span className="font-medium">{CHOICE_LABEL[piece.kind]}</span>
            <span className="min-w-0 text-muted-foreground wrap-anywhere">
              {piece.username}, <time dateTime={piece.created_at}>{timeSince(piece.created_at, now)}</time>
            </span>
            {piece.closed ? <Pill>Closed</Pill> : null}
          </p>
          <p className="text-xs text-muted-foreground">{about(piece).join(' · ')}</p>
        </div>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label={`More about ${piece.username}`}
              />
            }
          >
            <EllipsisVerticalIcon aria-hidden="true" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem
              onClick={() => account.mutate(() => api.setClosed(piece.account, !piece.closed))}
            >
              {piece.closed ? 'Open feedback for this account' : 'Close feedback for this account'}
            </DropdownMenuItem>
            {review === 'friends' ? (
              <DropdownMenuItem
                onClick={() => account.mutate(() => api.setFriend(piece.account, !piece.friend))}
              >
                {piece.friend ? 'No longer a friend' : 'This is a friend'}
              </DropdownMenuItem>
            ) : null}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <StrangersWords first={piece.first} second={piece.second} />
      {piece.marks.length === 0 ? null : (
        <p className="flex items-center gap-1.5 text-sm text-warning">
          <EyeIcon aria-hidden="true" className="size-4 shrink-0" />
          Look closer: {piece.marks.map((mark) => MARK_LABEL[mark]).join(', ')}
        </p>
      )}
      {piece.reason === null ? null : <p className="text-sm wrap-anywhere">Your answer: {piece.reason}</p>}
      <div className="flex flex-wrap gap-2">
        {piece.state === 'new' ? (
          <>
            <Button
              type="button"
              size="sm"
              variant="outline"
              aria-expanded={answering === 'plan'}
              onClick={() => toggle('plan')}
            >
              Plan
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              aria-expanded={answering === 'not_now'}
              onClick={() => toggle('not_now')}
            >
              Not now
            </Button>
          </>
        ) : (
          <Button
            type="button"
            size="sm"
            variant="outline"
            loading={answer.isPending}
            onClick={() => answer.mutate(() => api.reopen(piece.id))}
          >
            {piece.state === 'not_now' ? 'Read it again' : 'Not this: back to New'}
          </Button>
        )}
      </div>
      {answering === 'plan' ? (
        <PlanForm
          piece={piece}
          plans={plans}
          busy={answer.isPending}
          onPlan={(to) =>
            answer.mutate(() =>
              api.plan(
                piece.id,
                'plan' in to
                  ? { to: 'existing', plan: to.plan }
                  : { to: 'new', title: to.title, kind: piece.kind, page: piece.page },
              ),
            )
          }
        />
      ) : answering === 'not_now' ? (
        <NotNowForm
          busy={answer.isPending}
          onReason={(reason) => answer.mutate(() => api.notNow(piece.id, reason))}
        />
      ) : null}
      {problem === null ? null : (
        <p role="alert" className="text-sm text-destructive">
          {describeFeedbackError(problem)}
        </p>
      )}
    </li>
  )
}
