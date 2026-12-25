import { useMutation, useQuery } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cardsApi } from '@/net/cards'
import type { CardsApi } from '@/net/cards'
import type { FeedbackApi } from '@/net/feedback'
import { fixMarksApi } from '@/net/fixMarks'
import type { FixMarksApi } from '@/net/fixMarks'
import type { FeedbackKind, PlannedFeedback } from '@/protocol/generated'
import { CardReport } from './CardReport'
import { ContextChips, contextOf } from './ContextChips'
import type { Known, Part } from './ContextChips'
import { keepDraft, readDraft } from './draft'
import type { Draft } from './draft'
import { HelpSlot } from './HelpSlot'
import { feedbackClient, mineKey, plannedKey } from './queries'
import { closeFeedback } from './store'
import { TextBox } from './TextBox'
import { CHOICE_LABEL, CHOICES, describeFeedbackError, MAX_CHARS, QUESTIONS } from './words'

/** The clients the window talks to; tests and the development page bring their own. */
export interface FeedbackApis {
  feedback: FeedbackApi
  cards?: CardsApi
  marks?: FixMarksApi
}

/** Writing a piece: what it is about, one or two short boxes, and what goes along with them. */
export function WriteFeedback({
  account,
  known,
  apis,
  onYours,
}: {
  account: string
  known: Known
  apis: FeedbackApis
  /** Shows the writer's own list. */
  onYours: () => void
}) {
  const [draft, setDraft] = useState<Draft>(() => readDraft(account))
  const [without, setWithout] = useState<ReadonlySet<Part>>(new Set())
  const [sent, setSent] = useState<'feedback' | 'card' | 'me_too' | null>(null)
  const first = useRef<HTMLTextAreaElement>(null)
  const again = useRef<HTMLButtonElement>(null)
  const change = (part: Partial<Draft>): void => setDraft((now) => ({ ...now, ...part }))
  useEffect(() => keepDraft(account, draft), [account, draft])
  const { choice } = draft
  // A press on a kind leads straight into the first box.
  useEffect(() => {
    if (choice !== null) first.current?.focus({ preventScroll: true })
  }, [choice])
  useEffect(() => {
    if (sent !== null) again.current?.focus({ preventScroll: true })
  }, [sent])

  const sending = useMutation(
    {
      mutationFn: (kind: FeedbackKind) =>
        apis.feedback.send({
          kind,
          first: draft.first.trim(),
          second: draft.second.trim(),
          context: contextOf(known, without),
        }),
      onSuccess: () => finish('feedback'),
    },
    feedbackClient,
  )

  const planned = useQuery(
    { queryKey: plannedKey(account), queryFn: () => apis.feedback.planned(), staleTime: 60_000 },
    feedbackClient,
  )
  const meToo = useMutation(
    {
      mutationFn: (plan: PlannedFeedback) => apis.feedback.meToo(plan.id, true),
      onSuccess: () => {
        setSent('me_too')
        void feedbackClient.invalidateQueries({ queryKey: plannedKey(account) })
        void feedbackClient.invalidateQueries({ queryKey: mineKey(account) })
      },
    },
    feedbackClient,
  )

  function finish(what: 'feedback' | 'card'): void {
    // Only what was sent goes: words written for the other kind of report stay.
    change(what === 'card' ? { choice: null, card: null, note: '' } : { choice: null, first: '', second: '' })
    setWithout(new Set())
    setSent(what)
    void feedbackClient.invalidateQueries({ queryKey: mineKey(account) })
  }

  if (sent !== null) {
    return (
      <div className="grid justify-items-start gap-3">
        <div role="status" className="grid gap-1">
          <p className="text-sm font-medium">
            {sent === 'me_too' ? 'Counted with the others.' : 'Sent. Thank you.'}
          </p>
          <p className="text-sm text-muted-foreground">
            {sent === 'card'
              ? 'The card is marked for whoever fixes the cards.'
              : 'You see what became of it under Yours.'}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button
            ref={again}
            type="button"
            size="sm"
            onClick={() => {
              // The planned title says it, so the words are no draft any more.
              if (sent === 'me_too') keepDraft(account, { ...draft, first: '', second: '' })
              closeFeedback()
            }}
          >
            Done
          </Button>
          {sent === 'me_too' ? (
            <Button type="button" variant="ghost" size="sm" onClick={() => setSent(null)}>
              Send my text too
            </Button>
          ) : (
            <Button type="button" variant="ghost" size="sm" onClick={() => setSent(null)}>
              Write another
            </Button>
          )}
          {sent === 'card' ? null : (
            <Button type="button" variant="ghost" size="sm" onClick={onYours}>
              See yours
            </Button>
          )}
        </div>
      </div>
    )
  }

  const blank = draft.first.trim() === ''
  const send = (): void => {
    if (choice === null || choice === 'card' || sending.isPending) return
    if (blank) first.current?.focus()
    else sending.mutate(choice)
  }
  return (
    <div className="grid gap-3">
      <div role="group" aria-label="What is it about?" className="grid grid-cols-2 gap-1.5">
        {CHOICES.map((value) => (
          <Button
            key={value}
            type="button"
            size="sm"
            variant={choice === value ? 'default' : 'outline'}
            aria-pressed={choice === value}
            className="px-2"
            onClick={() => {
              sending.reset()
              change({ choice: value })
              first.current?.focus({ preventScroll: true })
            }}
          >
            {CHOICE_LABEL[value]}
          </Button>
        ))}
      </div>
      {choice === null ? (
        <p className="text-sm text-muted-foreground">
          Pick one, then a sentence is enough. An admin reads it.
        </p>
      ) : choice === 'card' ? (
        <CardReport
          draft={draft}
          onDraft={change}
          cards={apis.cards ?? cardsApi}
          marks={apis.marks ?? fixMarksApi}
          onSent={() => finish('card')}
        />
      ) : (
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault()
            send()
          }}
        >
          <TextBox
            ref={first}
            label={QUESTIONS[choice][0]}
            value={draft.first}
            most={MAX_CHARS}
            onChange={(value) => change({ first: value })}
            onSend={send}
          />
          <TextBox
            label={QUESTIONS[choice][1]}
            optional
            value={draft.second}
            most={MAX_CHARS}
            onChange={(value) => change({ second: value })}
            onSend={send}
          />
          <HelpSlot
            kind={choice}
            first={draft.first}
            second={draft.second}
            planned={planned.data ?? []}
            onMeToo={(plan) => {
              if (!meToo.isPending) meToo.mutate(plan)
            }}
          />
          <ContextChips
            known={known}
            without={without}
            onLeaveOut={(part) => setWithout((now) => new Set([...now, part]))}
          />
          {sending.isError || meToo.isError ? (
            <p role="alert" className="text-sm text-destructive">
              {describeFeedbackError(sending.error ?? meToo.error)}
            </p>
          ) : null}
          <div className="flex items-center justify-between gap-2">
            <p className="text-xs text-muted-foreground">An admin reads it. The answer comes under Yours.</p>
            <Button type="submit" aria-disabled={blank} loading={sending.isPending}>
              Send
            </Button>
          </div>
        </form>
      )}
    </div>
  )
}
