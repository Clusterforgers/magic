import { Hourglass } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { bankText } from './bankText'
import { playerOf } from './selectors'

/** How long a pod keeps saying that a seat spent an extension, in milliseconds. */
export const SPENT_MS = 5000

/**
 * The timer bank of a seat beside its name: how many timeouts it holds, in Arena's word, quiet at zero. When the count
 * drops the mark says so for a few seconds, so a spent one is seen by every seat. Beside the life (`room`) the word
 * stands only in a pod wide enough for it and the name: `name` in a line, never in a column; in a row of chips it goes
 * when the row is full (`data-terse`).
 */
export function BankMark({ seat, room = 'row' }: { seat: PlayerId; room?: 'row' | 'name' | 'none' }) {
  const bank = usePlay((state) => playerOf(state, seat)?.bank ?? 0)
  const last = useRef(bank)
  const [spent, setSpent] = useState(false)
  useEffect(() => {
    const before = last.current
    last.current = bank
    if (bank >= before) return undefined
    setSpent(true)
    const id = setTimeout(() => setSpent(false), SPENT_MS)
    return () => clearTimeout(id)
  }, [bank])
  if (bank === 0 && !spent) return null
  const text = bankText(bank, spent)
  const word = room === 'none' ? 'hidden' : room === 'name' ? '@max-[36rem]:hidden' : undefined
  return (
    <span
      role="img"
      aria-label={text}
      title={text}
      data-slot="bank-mark"
      data-give="1"
      data-terse=""
      data-bank={bank}
      data-spent={spent || undefined}
      className={cn(
        'inline-flex shrink-0 items-center gap-0.5 rounded whitespace-nowrap text-xs leading-4 font-medium tabular-nums',
        spent ? 'border border-warning bg-warning/15 text-foreground' : 'text-muted-foreground',
      )}
    >
      <Hourglass aria-hidden="true" className="size-3" />
      {spent ? (
        <span aria-hidden="true" data-words="" className={word}>
          Timeout
        </span>
      ) : null}
      <span aria-hidden="true">{spent ? `used, ${bank}` : bank}</span>
      <span aria-hidden="true" data-words={spent ? undefined : ''} className={spent ? undefined : word}>
        {spent ? 'left' : bank === 1 ? 'timeout left' : 'timeouts left'}
      </span>
    </span>
  )
}
