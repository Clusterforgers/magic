import { useMutation, useQuery } from '@tanstack/react-query'
import { useEffect, useId, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { fixMarksClient } from '@/features/fixmarks/client'
import { describeMarkError } from '@/features/fixmarks/errors'
import { isCardsUnavailable } from '@/net/cards'
import { BY_HAND } from '@/lib/byHand'
import type { CardsApi } from '@/net/cards'
import type { FixMarksApi } from '@/net/fixMarks'
import { MAX_NOTE_CHARS } from './draft'
import type { Draft } from './draft'
import { TextBox } from './TextBox'

/** How long typing rests before cards are looked for. */
const PAUSE_MS = 250
/** How many cards a search offers. */
const OFFERED = 5

function useRested(text: string): string {
  const [rested, setRested] = useState(text)
  useEffect(() => {
    const timer = window.setTimeout(() => setRested(text), PAUSE_MS)
    return () => window.clearTimeout(timer)
  }, [text])
  return rested
}

function PickCard({ api, onPick }: { api: CardsApi; onPick: (oracleId: string, name: string) => void }) {
  const [text, setText] = useState('')
  const asked = useRested(text.trim())
  const field = useId()
  const input = useRef<HTMLInputElement>(null)
  useEffect(() => input.current?.focus({ preventScroll: true }), [])
  const found = useQuery(
    {
      queryKey: ['feedback-cards', asked],
      queryFn: ({ signal }) => api.search({ text: asked, perPage: OFFERED }, signal),
      enabled: asked.length >= 2,
    },
    fixMarksClient,
  )
  const cards = asked.length < 2 ? [] : (found.data?.cards ?? [])
  return (
    <div className="grid gap-2">
      <label htmlFor={field} className="text-sm font-medium">
        Which card?
      </label>
      <Input
        id={field}
        ref={input}
        value={text}
        autoComplete="off"
        placeholder="Type its name"
        onChange={(event) => setText(event.target.value)}
      />
      <ul aria-label="Cards found" className="grid min-h-40 content-start gap-1">
        {cards.map((card) => (
          <li key={card.oracle_id} className="min-w-0">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="w-full justify-start"
              onClick={() => onPick(card.oracle_id, card.name)}
            >
              <span className="truncate">{card.name}</span>
            </Button>
          </li>
        ))}
        <li role="status" className="px-3 py-1 text-sm text-muted-foreground empty:hidden">
          {asked.length < 2
            ? ''
            : found.isError
              ? isCardsUnavailable(found.error)
                ? 'This server has no list of cards, so no card can be reported.'
                : 'The cards could not be looked up. Try again.'
              : found.isSuccess && cards.length === 0
                ? 'No card has this name.'
                : ''}
        </li>
      </ul>
    </div>
  )
}

/** "A card plays wrong": the card, a short note, and the account's own mark on it (docs/web.md, Fix marks). */
export function CardReport({
  draft,
  onDraft,
  cards,
  marks,
  onSent,
}: {
  draft: Draft
  onDraft: (change: Partial<Draft>) => void
  cards: CardsApi
  marks: FixMarksApi
  onSent: () => void
}) {
  const { card } = draft
  const box = useRef<HTMLTextAreaElement>(null)
  const chosen = card?.oracleId
  useEffect(() => {
    if (chosen !== undefined) box.current?.focus({ preventScroll: true })
  }, [chosen])
  const report = useMutation(
    {
      mutationFn: async () => {
        if (card === null) return
        const note = draft.note.trim()
        await marks.mark(card.oracleId, note === '' ? null : note)
        await fixMarksClient.invalidateQueries({ queryKey: ['fix-marks'] })
      },
      onSuccess: onSent,
    },
    fixMarksClient,
  )
  if (card === null) {
    return <PickCard api={cards} onPick={(oracleId, name) => onDraft({ card: { oracleId, name } })} />
  }
  const send = (): void => {
    if (!report.isPending) report.mutate()
  }
  return (
    <form
      className="grid gap-3"
      onSubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <div className="flex min-w-0 items-center justify-between gap-2">
        <p className="min-w-0 text-sm font-medium break-words">{card.name}</p>
        <Button type="button" variant="ghost" size="sm" onClick={() => onDraft({ card: null })}>
          Another card
        </Button>
      </div>
      <TextBox
        ref={box}
        label="What does it do wrong?"
        optional
        value={draft.note}
        most={MAX_NOTE_CHARS}
        onChange={(note) => onDraft({ note })}
        onSend={send}
      />
      <p className="text-xs text-muted-foreground">
        Until it is fixed the card is {BY_HAND}, unless it is known to play right.
      </p>
      {report.isError ? (
        <p role="alert" className="text-sm text-destructive">
          {describeMarkError(report.error)}
        </p>
      ) : null}
      <Button type="submit" loading={report.isPending} className="justify-self-end">
        Report card
      </Button>
    </form>
  )
}
