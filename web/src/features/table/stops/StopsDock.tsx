import { memo } from 'react'
import { anchor } from '@/features/learn/anchors'
import { FastForward, Gamepad2, Layers, SkipForward, SlidersHorizontal } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { usePlay } from '@/features/game/gameContext'
import { stackStopsOf } from '@/play/stackStops'
import { canSetStops } from '../selectors'
import { STOPS_BAR } from '../later'
import { paceMarks, stopsButtonName } from './stopModel'
import type { PaceMark } from './stopModel'
import { PASS_TURN } from './PassTurnToggle'
import { useFullControlKeys } from './useFullControlKeys'

const MARK_ICON: Record<PaceMark, typeof Gamepad2> = {
  fullControl: Gamepad2,
  passTurn: FastForward,
  skipTriggers: SkipForward,
  stackStops: Layers,
}

/**
 * The pace settings of the controls dock: one small "Stops" button that opens them all as a popover above it (the
 * stops' side and Keep, the step ladder where the top bar has no room for it, Full Control and its menu, "Auto-skip
 * triggers", "Pass until my turn" and the stack stops), so they take no room of the dock until they are wanted. The
 * button says at a glance what is held: the count of stops and a mark for each setting that is not at rest (Full
 * Control on, passing until the own turn, triggers auto-skipped, a stack-stop level other than the first). The popover
 * is in the page while open; the Keep toggle and the picked side live above it (`StopControlsProvider`), and the button
 * keeps the Control keys working. Beside a question's sentence (`compact`) the button is its icon and marks, named for a screen reader.
 */
export const StopsDock = memo(function StopsDock({ compact = false }: { compact?: boolean }) {
  const { shown, count, mode, passing, skipping, level } = usePlay(
    useShallow((state) => ({
      shown: canSetStops(state),
      count: state.stops.length,
      mode: state.fullControl,
      passing: state.yielding === PASS_TURN,
      skipping: state.autoChoices.skip_triggers === true,
      level: stackStopsOf(state.autoChoices),
    })),
  )
  useFullControlKeys(shown)
  if (!shown) return null
  const marks = paceMarks({ mode, passing, skipping, level })
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            data-slot="stops-button"
            {...anchor('stops.open')}
            variant="outline"
            size="sm"
            className="gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground aria-expanded:text-foreground"
            title="Stops, Full Control and auto-pass settings"
            aria-label={stopsButtonName(count, mode, marks)}
          />
        }
      >
        <SlidersHorizontal aria-hidden="true" />
        {compact ? null : <span aria-hidden="true">Stops</span>}
        {count > 0 ? (
          <span
            aria-hidden="true"
            data-slot="stops-count"
            className="rounded bg-foreground/15 px-1 text-xs leading-4 tabular-nums"
          >
            {count}
          </span>
        ) : null}
        {marks.map((mark) => {
          const Icon = MARK_ICON[mark]
          return (
            <Icon
              key={mark}
              aria-hidden="true"
              data-slot="pace-mark"
              data-mark={mark}
              className="text-primary"
            />
          )
        })}
      </PopoverTrigger>
      <PopoverContent
        side="top"
        align="end"
        data-stops-panel=""
        className="w-[21rem] max-w-[calc(100vw-1rem)] gap-0 p-0"
      >
        <PopoverTitle className="sr-only">Stops and Full Control</PopoverTitle>
        <STOPS_BAR.Part />
      </PopoverContent>
    </Popover>
  )
})
