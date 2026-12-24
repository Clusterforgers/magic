import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { counterChips, statusChips } from './cardModel'
import { ByHandMark } from './manual/ByHand'
import { GlyphMark, counterGlyph, statusGlyph } from './narrowMarks'

interface HeadMarksProps {
  /** The covered card. */
  id: ObjectId
  /** How many equal permanents the card stands for. */
  count?: number
  /** Words before the signs, such as the seat that controls the card. */
  children?: ReactNode
}

// More counters than this leave no name on the one line in view.
const MOST_COUNTERS = 1

/**
 * What a card says while another lies over all but its name line (`data-covered`): tapped, a counter, played by hand
 * and "×N", at the end of that line. The same marks lower on its face are under the next card. The card's spoken name
 * says them already, so these are for the eye alone.
 */
export function HeadMarks({ id, count = 1, children }: HeadMarksProps) {
  const object = usePlay((state) => state.objectsById[id])
  if (object === undefined) return null
  const tapped = statusChips(object, null).find((chip) => chip.kind === 'tapped')
  const counters = counterChips(object).slice(0, MOST_COUNTERS)
  return (
    <span
      aria-hidden="true"
      data-slot="head-marks"
      className="pointer-events-none absolute top-0.5 -right-1 z-10 flex max-w-full items-center gap-px empty:hidden"
    >
      {children}
      <ByHandMark object={object} spot="head" compact text="text-xs" />
      {counters.map((chip) => (
        <GlyphMark
          key={chip.key}
          glyph={counterGlyph(chip)}
          slot="head-counter"
          tone={chip.tone}
          quiet
          className="border border-foreground bg-background text-xs font-semibold text-foreground"
        />
      ))}
      {tapped === undefined && count < 2 ? null : (
        <span
          data-slot="head-count"
          className={cn(
            'flex h-4 items-center gap-px rounded-full bg-foreground text-xs leading-4 font-semibold text-background tabular-nums',
            count > 1 ? 'px-1' : 'px-0.5',
          )}
        >
          {tapped === undefined ? null : (
            <GlyphMark
              glyph={statusGlyph(tapped)}
              slot="head-tapped"
              tone={tapped.tone}
              quiet
              className="px-0"
            />
          )}
          {count > 1 ? `×${count}` : null}
        </span>
      )}
    </span>
  )
}
