import './headMarks.css'
import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { counterChips, statusChips } from './cardModel'
import { ByHandMark } from './manual/ByHand'
import { counterMarks } from './counterMarks'
import { useDrawnWidth } from './ImageFace'
import { tapMark } from './manaMade'
import { YieldMark } from './ManaStrip'
import { GlyphMark, statusGlyph } from './narrowMarks'

interface HeadMarksProps {
  /** The covered card. */
  id: ObjectId
  /** How many equal permanents the card stands for. */
  count?: number
  /** Words before the signs, such as the seat that controls the card. */
  children?: ReactNode
}

// The share of the line that a counter may take, and the least px that hold one: the rest is for the name.
const COUNTER_SHARE = 0.5
const COUNTER_PX = 36

/**
 * What a card says while another lies over all but its name line (`data-covered`): tapped, a counter, played by hand,
 * a tap that gives other than one mana and "×N", at the end of that line. The same marks lower on its face are under the next card. The card's spoken name
 * says them already, so these are for the eye alone.
 */
export function HeadMarks({ id, count = 1, children }: HeadMarksProps) {
  const object = usePlay((state) => state.objectsById[id])
  const width = useDrawnWidth('compact', true)
  if (object === undefined) return null
  const made = tapMark(object)
  const tapped = statusChips(object, null).find((chip) => chip.kind === 'tapped')
  // One place: the kind that matters most, and that it is not alone.
  const counters = counterMarks(counterChips(object), {
    span: Math.max(COUNTER_PX, width * COUNTER_SHARE),
    rows: 1,
    fontPx: 12,
    single: true,
  })
  return (
    <span
      aria-hidden="true"
      data-slot="head-marks"
      className="pointer-events-none absolute top-0.5 -right-1 z-10 flex max-w-full items-center gap-px empty:hidden"
    >
      {children}
      <ByHandMark object={object} spot="head" compact text="text-xs" />
      {made === null ? null : (
        <span
          data-slot="head-mana"
          className="flex h-4 shrink-0 items-center gap-0.5 rounded-full bg-background pr-1 pl-px text-xs font-semibold text-foreground tabular-nums"
        >
          <YieldMark mark={made} />
        </span>
      )}
      {counters.map((mark) => (
        <span
          key={mark.key}
          data-slot="head-counter"
          data-tone={mark.tone}
          title={mark.words}
          className="h-4 shrink-0 rounded-sm bg-background px-1 text-xs font-semibold whitespace-nowrap text-foreground ring-1 ring-foreground ring-inset"
        >
          {mark.text}
        </span>
      ))}
      {tapped === undefined && count < 2 ? null : (
        <span
          data-slot="head-count"
          data-count={count > 1 ? count : undefined}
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
