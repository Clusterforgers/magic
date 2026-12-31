import { RotateCcwIcon } from 'lucide-react'
import { useState } from 'react'
import type { ComponentProps } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { loadLastTable } from './lastTable'
import { useNextTable } from './useNextTable'
import type { AgainApi, NextTable } from './useNextTable'
import { someoneWaits, together } from './words'

/** The last table of this tab, for a page that is not its game: whom it was with, and the next one. */
export interface AgainOffer extends NextTable {
  others: readonly string[]
}

/** Reads the last table once and asks after it; null when this tab has none, or none of `game` when one is named. */
export function useAgainOffer(api: AgainApi, game?: string): AgainOffer | null {
  const [last] = useState(() => {
    const table = loadLastTable()
    return game === undefined || table?.game === game ? table : null
  })
  const [finished] = useState(() => (last === null ? null : { game: last.game, token: last.token }))
  const next = useNextTable(api, finished)
  return last === null ? null : { ...next, others: last.others }
}

/** One press back to the last table: outlined while nobody is there, filled once somebody waits. */
export function AgainLink({
  offer,
  size,
  className,
  short,
}: {
  offer: AgainOffer
  /** Beside other controls on a phone: its first words alone, or its sign alone; the title and the name say all of it. */
  short?: 'words' | 'sign' | undefined
  size?: ComponentProps<typeof Button>['size']
  className?: string
}) {
  const { next, going, problem, others, go } = offer
  const waits = someoneWaits(next)
  const who = next !== null && next.here.length > 0 ? next.here : others
  const text =
    problem ?? (waits ? `Play again: ${together(who)} waiting` : `Play again with ${together(who)}`)
  return (
    <Button
      size={size}
      variant="row"
      data-slot="again-link"
      data-waiting={waits || undefined}
      title={text}
      {...(short === undefined ? {} : { 'aria-label': text })}
      loading={going !== null}
      // The page's one filled button stays its own; who waits is told by the edge and the dot of a seat that is there.
      className={cn('min-w-0 shrink justify-start', waits && 'border-primary font-semibold', className)}
      onClick={() => go(true)}
    >
      {going !== null ? null : waits ? (
        <span aria-hidden="true" className="mx-1 size-2 shrink-0 rounded-full bg-success" />
      ) : (
        <RotateCcwIcon aria-hidden="true" />
      )}
      {short === 'sign' && problem === null ? null : (
        <span className="truncate">{short === 'words' && problem === null ? 'Play again' : text}</span>
      )}
    </Button>
  )
}
