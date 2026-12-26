/** The mana a seat can make now: the number, its kinds, and behind a press where it comes from. */
import { usePlay } from '@/features/game/gameContext'
import type { ManaNowView, PlayerId } from '@/protocol/generated'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { cn } from '@/lib/utils'
import { kindsOf, manaLines, manaSpoken } from './manaNow'
import { KindsDisc } from './ManaPips'
import { ManaDot } from './ManaPool'

/** The list behind the number: a line for each thing that makes mana. */
function ManaList({ now }: { now: ManaNowView }) {
  return (
    <>
      <PopoverTitle>{now.total} mana now</PopoverTitle>
      <dl
        data-slot="mana-from"
        className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-0.5 leading-snug"
      >
        {manaLines(now).map(({ key, what, mana }) => (
          <div key={key} className="contents">
            <dt>{what}</dt>
            <dd className="text-end font-semibold tabular-nums">{mana}</dd>
          </div>
        ))}
      </dl>
    </>
  )
}

/** A 44 px place for a finger around the number, which takes no room in its row. */
const FINGER =
  'pointer-coarse:relative pointer-coarse:after:absolute pointer-coarse:after:top-[calc(50%+var(--hit-shift,0px))] pointer-coarse:after:left-1/2 pointer-coarse:after:size-full pointer-coarse:after:min-h-11 pointer-coarse:after:min-w-11 pointer-coarse:after:-translate-1/2'

/**
 * How much mana a seat can make now, by the reckoning of the payments (`PlayerView.mana_now`): the number first, then a
 * symbol for each kind, with how much of it where those add up to the number. A press or the mouse over it lists where the
 * mana comes from. A row without room for the kinds keeps the number and one disc of their colors (`podRow.css`).
 * `plain` draws the same in a control that is pressed itself, such as a tile; `zero` keeps the place of a seat that can
 * make none.
 */
export function SeatMana({
  seat,
  className,
  bare = false,
  plain = false,
  zero = false,
  first = false,
}: {
  seat: PlayerId
  className?: string
  /** The number goes without its word, in a row crowded by what may kill the seat; `narrow`: in a narrow tile only. */
  bare?: boolean | 'narrow'
  plain?: boolean
  zero?: boolean
  /** The seat's own number, which its player plans by, gives way after every mark. */
  first?: boolean
}) {
  const now = usePlay((state) => state.view?.players.find((player) => player.seat === seat)?.mana_now)
  if (now === undefined)
    return zero ? (
      <span data-slot="mana-sources" className="px-1 text-xs text-muted-foreground">
        <span className="font-semibold tabular-nums">0</span> mana
      </span>
    ) : null
  const kinds = kindsOf(now)
  // A source of either color counts for both, so the numbers of the kinds stand only where they add up to the total.
  const counted = kinds.length > 1 && kinds.reduce((sum, { count }) => sum + count, 0) === now.total
  const look = cn('items-center gap-1 text-xs text-muted-foreground inline-flex rounded-full px-1', className)
  const drawn = (
    <>
      <span aria-hidden="true" data-slot="mana-total" className="inline-flex items-center gap-1">
        <span className="text-sm font-semibold text-foreground tabular-nums">{now.total}</span>
        {bare === true ? null : <span className={bare ? '@max-[13rem]/tile:hidden' : undefined}>mana</span>}
        <span data-slot="mana-disc">
          <KindsDisc kinds={kinds.map(({ type }) => type)} className="size-3.5" />
        </span>
      </span>
      <span aria-hidden="true" data-words="" className={cn('inline-flex items-center', counted && 'gap-1')}>
        {kinds.map(({ type, count }) => (
          <span key={type} data-source={type} className="inline-flex items-center gap-px">
            <ManaDot type={type} className="size-3.5" />
            {counted ? <span className="font-semibold tabular-nums">{count}</span> : null}
          </span>
        ))}
      </span>
    </>
  )
  const spoken = manaSpoken(now)
  const marks = {
    'data-slot': 'mana-sources',
    'data-terse': '',
    // On the one line of another seat's low pod what binds the seat comes before what it could pay.
    'data-give': first ? '0' : '1',
  }
  if (plain)
    return (
      <span role="img" aria-label={spoken} title={spoken} {...marks} className={look}>
        {drawn}
      </span>
    )
  return (
    <Popover>
      <PopoverTrigger
        openOnHover
        delay={250}
        {...marks}
        className={cn(
          look,
          FINGER,
          // Eight px more to press than the line is high, which its row does not see.
          'pointer-fine:relative pointer-fine:after:absolute pointer-fine:after:inset-x-0 pointer-fine:after:-inset-y-1 cursor-help outline-primary hover:brightness-125 focus-visible:outline-2',
        )}
      >
        {/* As text, not a label: what the number says to the eye is another wording of it. */}
        <span className="sr-only">{spoken}</span>
        {drawn}
      </PopoverTrigger>
      <PopoverContent
        align="start"
        data-slot="mana-words"
        className="w-auto max-w-72 min-w-44 gap-1.5 p-3 text-sm"
      >
        <ManaList now={now} />
      </PopoverContent>
    </Popover>
  )
}
