import { UsersIcon } from 'lucide-react'
import { useContext } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { consultable, useOwnAdvice } from './consult'
import { lazyPart } from './lazyPart'
import { useSeatNamer } from './names'
import { OverlayPlaceContext } from './prompt/choiceOverlay'
import { HomeSlotsContext } from './prompt/useDecisionHome'

const CONSULT = lazyPart(() => import('./ConsultPanel').then((module) => module.ConsultPanel))

/**
 * During the opening hands, a button for each teammate the viewer may advise, opening their hand and the suggestions
 * (`ConsultPanel`); nothing at a table whose teams take their own turns, or once the teammate is done.
 */
export function TeamConsult({ hung, className }: { hung: boolean; className?: string }) {
  const seats = usePlay(useShallow(consultable))
  const name = useSeatNamer()
  const place = useContext(OverlayPlaceContext)
  const small = useContext(HomeSlotsContext)?.small === true
  // One copy: under the strip of a phone, upright or on its side, the opening list's elsewhere.
  if (seats.length === 0 || (place.phone || (small && !place.floats)) !== hung) return null
  return (
    <span data-slot="team-consult" className={cn('inline-flex shrink-0 gap-1', className)}>
      {seats.map((seat) => (
        <Popover key={seat}>
          <PopoverTrigger
            render={<Button size="sm" variant="outline" className="h-7 gap-1 px-2" data-consult={seat} />}
          >
            <UsersIcon aria-hidden="true" />
            Advise {name(seat)}
          </PopoverTrigger>
          <PopoverContent align="center" className="w-[min(36rem,calc(100vw-1rem))] p-3">
            <CONSULT.Part seat={seat} />
          </PopoverContent>
        </Popover>
      ))}
    </span>
  )
}

/** The teammate's advice beside the viewer's own keep or mulligan (CR 805.3a); nothing without one. */
export function OwnAdvice() {
  const advice = useOwnAdvice()
  if (advice === null) return null
  return (
    <p data-slot="consult-advice" role="status" className="min-w-0 text-sm font-medium">
      {advice.text}
    </p>
  )
}
