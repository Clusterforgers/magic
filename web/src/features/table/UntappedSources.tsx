import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { ManaType, PlayerId } from '@/protocol/generated'
import { cn } from '@/lib/utils'
import { ManaDot } from './ManaPool'
import { SOURCE_KINDS, sourceCounts, sourceTotal } from './untappedSources'
import { NO_IDS } from './selectors'

/** A disc with an even slice for each of the kinds. */
function disc(kinds: readonly ManaType[]): string {
  const slice = 100 / kinds.length
  const stops = kinds.map(
    (kind, at) => `var(--mana-${kind.toLowerCase()}) ${at * slice}% ${(at + 1) * slice}%`,
  )
  return `conic-gradient(${stops.join(', ')})`
}

/**
 * The untapped mana sources of a seat by colour: a symbol and its number for every kind at least one source can make,
 * so a glance tells what the seat could still pay. Draws nothing while no source is untapped. `dense` draws them
 * close, so the six kinds stand on one line of a pod column. With `total` a row without room for them says how many
 * sources there are in one figure, whose disc has their colours and which says that it is mana.
 */
export function UntappedSources({
  seat,
  className,
  dense = false,
  total = false,
  bare = false,
}: {
  seat: PlayerId
  className?: string
  dense?: boolean
  total?: boolean
  /** The one figure goes without its word, in a row crowded by what may kill the seat; `narrow`: in a narrow tile only. */
  bare?: boolean | 'narrow'
}) {
  const counts = usePlay(
    useShallow((state) => {
      const ids = state.view?.battlefield.cards ?? NO_IDS
      const own = ids.map((id) => state.objectsById[id]).filter((object) => object?.controller === seat)
      return [...sourceCounts(own, seat), total ? sourceTotal(own, seat) : 0]
    }),
  )
  const shown = SOURCE_KINDS.flatMap((type, index) => {
    const count = counts[index] ?? 0
    return count > 0 ? [{ type, count }] : []
  })
  if (shown.length === 0) return null
  return (
    <div
      role="group"
      aria-label="Untapped mana sources"
      data-slot="mana-sources"
      data-terse={total ? '' : undefined}
      // On the one line of a low pod what binds the seat comes before what it could pay.
      data-give={total && dense ? '1' : undefined}
      className={cn(
        'flex flex-wrap items-center gap-y-0.5 text-xs text-muted-foreground',
        dense ? 'gap-x-0.5' : 'gap-x-1.5',
        className,
      )}
    >
      {total ? (
        <span
          aria-hidden="true"
          data-slot="mana-total"
          title={`${counts.at(-1) ?? 0} untapped mana sources: ${shown.map(({ type, count }) => `${count} ${type.toLowerCase()}`).join(', ')}`}
          className="items-center gap-0.5"
        >
          <span
            className="size-3.5 rounded-full ring-1 ring-foreground/25"
            style={{ background: disc(shown.map(({ type }) => type)) }}
          />
          <span className="font-semibold tabular-nums">{counts.at(-1)}</span>
          {bare === true ? null : <span className={bare ? '@max-[13rem]/tile:hidden' : undefined}>mana</span>}
        </span>
      ) : null}
      {shown.map(({ type, count }) => (
        <span
          key={type}
          data-source={type}
          data-words=""
          className={cn('inline-flex items-center', dense ? 'gap-px' : 'gap-0.5')}
        >
          <ManaDot type={type} className={dense ? 'size-3.5' : undefined} />
          <span className="font-semibold tabular-nums" aria-hidden="true">
            {count}
          </span>
          <span className="sr-only">
            {count} untapped {type.toLowerCase()} {count === 1 ? 'source' : 'sources'}
          </span>
        </span>
      ))}
    </div>
  )
}
