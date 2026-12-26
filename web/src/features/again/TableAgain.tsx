import { RotateCcwIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { useNextTable } from './useNextTable'
import type { AgainApi, Finished } from './useNextTable'
import { againText, someoneWaits } from './words'

/**
 * The same table again after a game with others: Play again comes in ready, on the deck just played; Another deck comes
 * in to choose first. The buttons are the same whether this player is the first to press or the others wait already;
 * only the line over them says which, in room kept for it.
 */
export function TableAgain({
  api,
  finished,
  others,
}: {
  api: AgainApi
  finished: Finished
  /** What the others at the table are called. */
  others: readonly string[]
}) {
  const { next, going, problem, go } = useNextTable(api, finished)
  const waits = someoneWaits(next)
  return (
    <div data-slot="table-again" className="grid basis-full gap-2">
      <p
        aria-live="polite"
        data-slot="again-words"
        data-waiting={waits || undefined}
        className={cn(
          'flex min-w-0 items-center gap-2 text-base',
          problem !== null ? 'text-destructive' : waits ? 'font-medium' : 'text-muted-foreground',
        )}
      >
        {waits && problem === null ? (
          <span aria-hidden="true" className="size-2.5 shrink-0 rounded-full bg-support-verified" />
        ) : null}
        <span className={cn('min-w-0', problem === null && 'truncate')}>
          {problem ?? againText(next, others)}
        </span>
      </p>
      <div className="flex gap-2 sm:gap-3">
        <Button size="lg" className="max-sm:flex-1" loading={going === 'ready'} onClick={() => go(true)}>
          {going === 'ready' ? null : <RotateCcwIcon aria-hidden="true" />}
          Play again
        </Button>
        <Button
          size="lg"
          variant="outline"
          className="max-sm:flex-1 max-sm:px-3"
          loading={going === 'choose'}
          onClick={() => go(false)}
        >
          Another deck
        </Button>
      </div>
    </div>
  )
}
