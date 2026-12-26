import { CheckIcon } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import type { FeedbackKind, PlannedFeedback } from '@/protocol/generated'
import { alike } from './alike'
import { tipFor } from './tips'

/**
 * The one line of help under the boxes: a private link first, then a planned title that looks alike with "Me too",
 * then a tip. Its room is kept, so nothing moves while it comes and goes.
 */
export function HelpSlot({
  kind,
  first,
  second,
  planned,
  onMeToo,
}: {
  kind: FeedbackKind
  first: string
  second: string
  planned: readonly PlannedFeedback[]
  onMeToo: (plan: PlannedFeedback) => void
}) {
  const [turn, setTurn] = useState(0)
  const tip = tipFor(kind, first, second)
  const found = tip?.id === 'key' ? [] : alike(`${first} ${second}`, planned)
  const plan = found[turn % Math.max(1, found.length)]
  return (
    <div data-slot="feedback-help" aria-live="polite" className="min-h-15 text-sm">
      {plan !== undefined ? (
        <div className="grid gap-1">
          <p className="flex items-baseline justify-between gap-2 text-xs text-muted-foreground">
            <span>
              {found.length === 1 ? 'Planned: is it this one?' : 'Planned: is it one of these?'} “Me too” is
              enough.
            </span>
            {found.length > 1 ? (
              <button
                type="button"
                className="hit-area relative shrink-0 underline-offset-4 hover:underline"
                onClick={() => setTurn((now) => now + 1)}
              >
                Next ({(turn % found.length) + 1} of {found.length})
              </button>
            ) : null}
          </p>
          <div className="flex min-w-0 items-center justify-between gap-2">
            <p className="min-w-0 font-medium break-words">{plan.title}</p>
            {plan.mine ? (
              <span className="flex h-8 shrink-0 items-center gap-1 text-muted-foreground">
                <CheckIcon aria-hidden="true" className="size-4" />
                You said it
              </span>
            ) : (
              <Button type="button" variant="outline" size="sm" onClick={() => onMeToo(plan)}>
                Me too
              </Button>
            )}
          </div>
        </div>
      ) : tip !== null ? (
        <p data-tip={tip.id} className={tip.id === 'key' ? 'text-destructive' : 'text-muted-foreground'}>
          {tip.text}
        </p>
      ) : null}
    </div>
  )
}
