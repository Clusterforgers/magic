/** The time line of a replay: its turns in their players' colours, every life as a thin line, the moments as marks and one slider over all of it. */
import { memo, useMemo } from 'react'
import type { CSSProperties } from 'react'
import { seatHueStyle } from '@/features/table/PodParts'
import { useCoarsePointer } from '@/features/table/useCoarsePointer'
import { cn } from '@/lib/utils'
import type { PlayerId, ReplayMoment } from '@/protocol/generated'
import { MOMENT_ICON } from './momentWords'
import { bandsOf, lifePath, lifeTop, livesAt, turnAt } from './outline'
import type { Outline } from './outline'
import './timeLine.css'

/** How many turns carry their number at most: a line across the window, and one across a phone. */
const NUMBERS = { wide: 40, narrow: 9 }

/** Every how many turns a number stands, so that at most `most` of `turns` have one. */
const numberEvery = (turns: number, most: number): number =>
  [1, 5, 10, 20, 50].find((every) => turns / every <= most) ?? 100

/** The part of the line that stays as it is while the replay plays. */
const Ground = memo(function Ground({ outline, narrow }: { outline: Outline; narrow: boolean }) {
  const { total, life } = outline
  const span = Math.max(1, total - 1)
  const bands = useMemo(() => bandsOf(outline), [outline])
  const top = lifeTop(life)
  const every = numberEvery(bands.length, narrow ? NUMBERS.narrow : NUMBERS.wide)
  return (
    <>
      <svg
        aria-hidden="true"
        data-slot="replay-life"
        viewBox={`0 0 ${span} 100`}
        preserveAspectRatio="none"
        className="absolute inset-x-0 top-0 h-[calc(100%-1rem)] w-full overflow-visible"
      >
        {bands.map((band) => (
          <rect
            key={band.turn}
            x={band.from}
            width={Math.max(0, Math.min(span, band.to) - band.from)}
            height={100}
            style={seatHueStyle(band.seat)}
            className="replay-band"
          />
        ))}
        {life.map((line, seat) => (
          <path
            key={seat}
            data-seat={seat}
            d={lifePath(line, top, span)}
            vectorEffect="non-scaling-stroke"
            style={seatHueStyle(seat)}
            className="replay-life"
          />
        ))}
      </svg>
      <div aria-hidden="true" data-slot="replay-turns" className="absolute inset-x-0 bottom-0 h-4">
        {bands.map((band) => (
          <span
            key={band.turn}
            style={
              {
                ...seatHueStyle(band.seat),
                left: `${(band.from / span) * 100}%`,
                width: `${(Math.max(0, Math.min(span, band.to) - band.from) / span) * 100}%`,
              } as CSSProperties
            }
            className="replay-turn absolute inset-y-0 flex justify-center text-xs leading-4 tabular-nums"
          >
            {band.turn % every === 0 ? <span className="replay-turn-number">{band.turn}</span> : null}
          </span>
        ))}
      </div>
    </>
  )
})

interface TimeLineProps {
  outline: Outline
  /** The step shown. */
  index: number
  /** Whether the line is as narrow as a phone. */
  narrow?: boolean
  nameOf: (seat: PlayerId) => string
  textOf: (moment: ReplayMoment) => string
  onStep: (step: number) => void
  onMoment: (moment: ReplayMoment) => void
}

/** "Step 120 of 540, turn 9, Bo’s turn. Ada 12, Bo 31": the place in words. */
function placeText({ outline, index, nameOf }: Pick<TimeLineProps, 'outline' | 'index' | 'nameOf'>): string {
  const turn = turnAt(outline.turns, index)
  const lives = livesAt(outline.life, index).map((life, seat) => `${nameOf(seat)} ${life ?? ''}`)
  return [
    `Step ${index + 1} of ${outline.total}`,
    turn === undefined ? null : `, turn ${turn.turn}, ${nameOf(turn.seat)}’s turn`,
    lives.length === 0 ? null : `. Life: ${lives.join(', ')}`,
  ].join('')
}

export function TimeLine({
  outline,
  index,
  narrow = false,
  nameOf,
  textOf,
  onStep,
  onMoment,
}: TimeLineProps) {
  const coarse = useCoarsePointer()
  const span = Math.max(1, outline.total - 1)
  const text = placeText({ outline, index, nameOf })
  return (
    <div data-slot="replay-line" className="relative h-10 min-w-0 flex-1 pointer-coarse:h-11">
      <Ground outline={outline} narrow={narrow} />
      <input
        type="range"
        aria-label="Step"
        aria-valuetext={text}
        title={text}
        min={0}
        max={span}
        value={index}
        onChange={(event) => onStep(Number(event.target.value))}
        className="replay-slider absolute inset-0 size-full"
      />
      {/* A press on a turn's number goes to its start; the keyboard has Shift and the arrows for it. */}
      <div
        aria-hidden="true"
        data-slot="replay-turn-press"
        className="absolute inset-x-0 bottom-0 h-4 cursor-pointer pointer-coarse:pointer-events-none"
        onClick={(event) => {
          const { left, width } = event.currentTarget.getBoundingClientRect()
          const step = ((event.clientX - left) / Math.max(1, width)) * span
          onStep(turnAt(outline.turns, step)?.step ?? 0)
        }}
      />
      {outline.moments.map((moment) => {
        const Icon = MOMENT_ICON[moment.kind]
        const words = textOf(moment)
        const now = moment.from <= index && index <= moment.to
        // The same moments stand below as buttons with their words, so a mark is a shortcut for the mouse alone.
        const mark = {
          'aria-hidden': true,
          title: words,
          'data-slot': 'replay-mark',
          'data-now': now || undefined,
          style: { ...seatHueStyle(moment.seat), left: `${(Math.min(span, moment.to) / span) * 100}%` },
          className:
            'replay-mark absolute top-0 flex size-5 -translate-x-1/2 items-center justify-center rounded-full',
        } as const
        const key = `${moment.kind}-${moment.to}-${moment.against ?? ''}`
        return coarse ? (
          <span key={key} {...mark} className={cn(mark.className, 'pointer-events-none')}>
            <Icon className="size-3" />
          </span>
        ) : (
          <button key={key} type="button" tabIndex={-1} {...mark} onClick={() => onMoment(moment)}>
            <Icon className="size-3" />
          </button>
        )
      })}
    </div>
  )
}
