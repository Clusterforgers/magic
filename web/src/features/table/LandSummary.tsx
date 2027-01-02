/**
 * A board's lands as one chip of its pod (`LandFoldContext`): "Lands 7" and, beyond a phone, how many are tapped while folded,
 * "Hide lands" while they are laid out, the land names on hover, and a press that turns that board's lands out or in
 * (the table menu's "Show lands" turns every board). Folded, the board gives the lands' room to its creatures and other
 * permanents.
 */
import { useSeatAnchor } from '@/features/learn/seatAnchors'
import { ChevronDownIcon, ChevronRightIcon, MountainIcon } from 'lucide-react'
import { memo, useContext } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { LandFoldContext, landIdsOf, landNames, landTally, landWords } from './landFold'
import { DENSITY } from './PodParts'
import type { ChipDensity } from './PodParts'

/** The lands chip of a seat's pod; nothing outside a fold or for a seat without lands. */
export const LandSummary = memo(function LandSummary({
  seat,
  owner,
  density,
  short = false,
}: {
  seat: PlayerId
  owner: string
  density: ChipDensity
  /** A pod column's chip keeps to "Lands 7" while the lands are laid out too: its chevron and name say which way it turns. */
  short?: boolean
}) {
  const coach = useSeatAnchor(seat, 'lands-chip')
  const fold = useContext(LandFoldContext)
  const tally = usePlay(
    useShallow((state) => {
      const { count, tapped, names } = landTally(landIdsOf(state, seat), state.objectsById)
      return { count, tapped, names: landNames(names) }
    }),
  )
  if (fold === null || tally.count === 0) return null
  const words = landWords(tally)
  const Chevron = fold.open ? ChevronDownIcon : ChevronRightIcon
  return (
    <button
      type="button"
      data-slot="land-summary"
      // In a row too short for all its chips the words go first: the open mana beside it says more.
      data-terse=""
      {...coach}
      data-open={fold.open || undefined}
      aria-expanded={fold.open}
      aria-label={`${fold.open ? 'Hide' : 'Show'} ${owner}'s lands: ${words}`}
      title={`${fold.open ? 'Hide' : 'Show'} lands: ${tally.names}`}
      onClick={(event) => {
        // The pod and the board around it attack the seat on a click while an attack is aimed; this press is the chip's.
        event.stopPropagation()
        fold.toggle()
      }}
      className={cn(
        DENSITY[density].chip,
        'relative hit-area cursor-pointer text-muted-foreground outline-offset-2 outline-primary hover:text-foreground focus-visible:outline-2',
        fold.open && 'ring-1 ring-brass',
      )}
    >
      <MountainIcon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
      <span aria-hidden="true" className="min-w-0 truncate tabular-nums">
        {fold.open && !short ? (
          // A narrow pod keeps the room for its zones: the mountain and the chevron say it.
          <span data-words="" className="@max-md:hidden">
            Hide lands
          </span>
        ) : (
          <>
            <span data-words="">Lands </span>
            {tally.count}
            {tally.tapped === 0 ? null : (
              <span data-words="" className={cn('font-normal max-sm:hidden', short && 'hidden')}>
                {' '}
                · {tally.tapped} tapped
              </span>
            )}
          </>
        )}
      </span>
      <Chevron aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
    </button>
  )
})
