import { memo } from 'react'
import { cn } from '@/lib/utils'
import type { ObjectId, PlayerId } from '@/protocol/generated'
import { useCardForecast, useSeatForecast } from './forecast'

interface ForecastBadgeProps {
  /** The words ("+3/+3 → 7/7", "3 damage · will die", "−3 → 17"). */
  words: string
  /** On a card it sits across the middle, over the art; on a pod it is a chip in the row of the life figure. */
  place: 'card' | 'pod'
  /** The card lies on its side: its face is low and has its name in one line. */
  turned?: boolean
}

// Over the middle of the card, or as far under it as the name reaches on a small one: two lines of it on an upright card,
// one on a card on its side, whose face is 5/7 of its width high at the top of its box.
const UPRIGHT = 'top-1/2 translate-y-[max(-50%,calc(2.25rem-var(--card-h)/2))]'
const TURNED = 'top-[calc(var(--card-w)*5/14)] translate-y-[max(-50%,calc(1.25rem-var(--card-w)*5/14))]'

/**
 * What the top stack item will do to one card or seat, in the fewest words: a dark badge across the middle of a card,
 * over its art and clear of its name, or a chip beside a seat's life (docs/ui-design.md, Forecast). Read by a screen
 * reader as "Forecast: …".
 */
export function ForecastBadge({ words, place, turned = false }: ForecastBadgeProps) {
  return (
    <span
      data-slot="stack-forecast"
      data-place={place}
      role="note"
      aria-label={`Forecast: ${words}`}
      title={words}
      className={cn(
        'pointer-events-none rounded-lg bg-neutral-900 px-1.5 text-xs font-bold text-white tabular-nums shadow-sm ring-1 ring-white/70',
        place === 'card'
          ? 'absolute inset-x-0.5 z-10 mx-auto w-fit text-center leading-3.5 text-balance'
          : 'inline-block max-w-full shrink-0 truncate leading-4',
        place === 'card' && (turned ? TURNED : UPRIGHT),
      )}
    >
      {words}
    </span>
  )
}

/** The forecast badge of a card on the table; nothing when the top stack item leaves it as it is. */
export const CardForecast = memo(function CardForecast({ id, turned }: { id: ObjectId; turned: boolean }) {
  const words = useCardForecast(id)
  return words === null ? null : <ForecastBadge words={words} place="card" turned={turned} />
})

/** The forecast chip of a seat's pod; nothing when the top stack item leaves the seat as it is. */
export function SeatForecast({ seat }: { seat: PlayerId }) {
  const words = useSeatForecast(seat)
  return words === null ? null : <ForecastBadge words={words} place="pod" />
}
