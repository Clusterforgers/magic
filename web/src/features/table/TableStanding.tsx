import { Moon, Sun, Timer } from 'lucide-react'
import { useMemo } from 'react'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { usePlay } from '@/features/game/gameContext'
import type { LastingView, PlayerId, PlayerView } from '@/protocol/generated'
import { useSourceLit } from './modifiers'
import { useSeatNamer, useViewerSeat } from './names'
import { lastingDetails } from './playerEffects'
import { SeatDot } from './PodParts'
import { dayLine, standingLines } from './standing'
import type { StandingLine } from './standing'
import { RulesInStanding } from './TableRules'
import { SymbolText } from './SymbolText'

const NONE: readonly LastingView[] = []
const NOBODY: readonly PlayerView[] = []

function Line({ line, owner }: { line: StandingLine; owner: string | null }) {
  const light = useSourceLit((state) => state.light)
  return (
    <li
      data-slot="standing-line"
      className="grid gap-0.5 rounded-sm"
      // The board points at the cards a line names while the pointer rests on it.
      onPointerEnter={() => light(line.ids)}
      onPointerLeave={() => light([])}
    >
      <span className="flex flex-wrap items-center gap-x-1.5 font-semibold">
        {line.seat === undefined ? null : <SeatDot seat={line.seat} className="size-2" />}
        {line.title}
        {owner === null ? null : <span className="font-normal text-muted-foreground">{owner}</span>}
        {line.until === '' ? null : (
          <span data-slot="standing-until" className="ms-auto text-xs font-normal text-muted-foreground">
            {line.until}
          </span>
        )}
      </span>
      {line.text === '' ? null : (
        <span className="leading-snug">
          <SymbolText text={line.text} />
        </span>
      )}
    </li>
  )
}

/**
 * What stands for the whole table and no card shows, in the top bar: a sun or a moon while it is day or night, a clock
 * with the number of things that wait or last (a delayed trigger, "can't cast spells this turn"). It opens the list in
 * words. Nothing is drawn while there is nothing. Everything it says is public. A phone's bar has no room for the
 * number: the signs alone stand in 44 px there, and the name of the button and the list say how many.
 */
export function TableStanding({ compact = false }: { compact?: boolean }) {
  const day = usePlay((state) => state.view?.turn.day_night)
  const lasting = usePlay((state) => state.view?.lasting ?? NONE)
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const players = usePlay((state) => (lasting.length === 0 ? NOBODY : (state.view?.players ?? NOBODY)))
  const lines = useMemo(
    () => standingLines(lasting, { name, viewer }, (source) => lastingDetails(source, players, name)),
    [lasting, name, viewer, players],
  )
  const first = dayLine(day)
  const whose = (seat: PlayerId) => (seat === viewer ? 'yours' : `${name(seat)}'s`)
  const light = useSourceLit((state) => state.light)
  if (first === null && lines.length === 0) return null
  const Sky = day === 'Night' ? Moon : Sun
  const words = [
    ...(day === undefined ? [] : [day]),
    ...(lines.length === 0 ? [] : [`${lines.length} in effect`]),
  ].join(', ')
  return (
    <Popover onOpenChange={(open) => (open ? undefined : light([]))}>
      <PopoverTrigger
        render={
          <Button
            data-slot="table-standing"
            variant="outline"
            size={compact ? 'xs' : 'sm'}
            className="shrink-0 gap-1.5 px-2 max-sm:w-11 max-sm:gap-0.5 max-sm:border-transparent max-sm:bg-transparent max-sm:px-0 pointer-coarse:min-w-11"
            aria-label={`On the table: ${words}`}
            title={[...(first === null ? [] : [first]), ...lines]
              .map((line) =>
                [`${line.title}:`, line.text, line.until].filter((part) => part !== '').join(' '),
              )
              .join('\n')}
          />
        }
      >
        {day === undefined ? null : <Sky aria-hidden="true" className="text-primary" />}
        {lines.length === 0 ? null : (
          <span aria-hidden="true" className="flex items-center gap-1 tabular-nums">
            <Timer className="text-warning" />
            <span className="max-sm:hidden">{lines.length}</span>
          </span>
        )}
      </PopoverTrigger>
      <PopoverContent align="end" className="w-80 max-w-[calc(100vw-1rem)] gap-2 p-3">
        <PopoverTitle className="text-sm font-semibold">In effect now</PopoverTitle>
        <ul aria-label="In effect now" className="grid max-h-[50vh] gap-2 overflow-y-auto text-sm">
          {first === null ? null : <Line line={first} owner={null} />}
          {lines.map((line) => (
            <Line key={line.key} line={line} owner={line.seat === undefined ? null : whose(line.seat)} />
          ))}
        </ul>
        <RulesInStanding />
      </PopoverContent>
    </Popover>
  )
}
