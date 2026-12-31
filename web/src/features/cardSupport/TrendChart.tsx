import { useState } from 'react'
import type { KeyboardEvent, PointerEvent } from 'react'
import { cn } from '@/lib/utils'
import type { SupportPoint } from '@/protocol/generated'
import { BANDS, cardsIn, trendOf } from './bands'
import type { Band } from './bands'
import { BandWord } from './BandWord'
import { percent, shortDate } from './model'

const shareOf = (band: Band, point: SupportPoint): string => percent(cardsIn(band, point.states), point.cards)

/** Every group's share at `point`, as one sentence part. */
const inWords = (point: SupportPoint): string =>
  BANDS.map((band) => `${band.word} ${shareOf(band, point)}`).join(', ')

/**
 * How the cards spread over the groups in the stored snapshots: a band for each, stacked to 100%, with the newest
 * shares in the legend and a crosshair with a snapshot's shares under a pointer or the arrow keys. The same numbers
 * are a table under "Show as table".
 */
export function TrendChart({ history }: { history: readonly SupportPoint[] }) {
  const { points, shapes } = trendOf(history)
  const [active, setActive] = useState<number | null>(null)
  const first = points[0]?.point
  const last = points[points.length - 1]?.point
  if (first === undefined || last === undefined) return null
  const shown = active === null ? undefined : points[active]

  const nearest = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect()
    const x = ((event.clientX - box.left) / Math.max(1, box.width)) * 100
    let best = 0
    points.forEach((p, at) => {
      if (Math.abs(p.x - x) < Math.abs((points[best]?.x ?? 0) - x)) best = at
    })
    setActive(best)
  }
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const at = active ?? points.length - 1
    if (event.key === 'ArrowLeft') setActive(Math.max(0, at - 1))
    else if (event.key === 'ArrowRight') setActive(Math.min(points.length - 1, at + 1))
    else if (event.key === 'Escape') setActive(null)
    else return
    event.preventDefault()
  }

  return (
    <figure className="grid content-start gap-2" aria-labelledby="trend-title">
      <figcaption id="trend-title" className="text-sm font-medium">
        Share of each group over time
        <span className="font-normal text-muted-foreground">{` · ${points.length} ${points.length === 1 ? 'snapshot' : 'snapshots'}`}</span>
      </figcaption>
      <div className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-2">
        <div
          className="flex h-40 flex-col justify-between text-xs text-muted-foreground tabular-nums"
          aria-hidden="true"
        >
          <span>100%</span>
          <span>50%</span>
          <span>0%</span>
        </div>
        <div
          role="img"
          tabIndex={0}
          aria-label={`${shortDate(first.taken_at)}: ${inWords(first)}. ${shortDate(last.taken_at)}: ${inWords(last)}. Arrow keys step through the snapshots.`}
          data-slot="trend"
          className="relative h-40 touch-pan-y"
          onPointerMove={nearest}
          onPointerDown={nearest}
          onPointerLeave={() => setActive(null)}
          onKeyDown={onKey}
          onBlur={() => setActive(null)}
        >
          {shapes.map(({ band, clip }) => (
            <div
              key={band.key}
              data-band={band.key}
              aria-hidden="true"
              className={cn('absolute inset-0', band.fill)}
              style={{ clipPath: clip }}
            />
          ))}
          <svg
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="absolute inset-0 size-full"
            aria-hidden="true"
          >
            {shapes.slice(0, -1).map(({ band, edge }) => (
              <polyline
                key={band.key}
                points={edge}
                fill="none"
                className="stroke-surface"
                strokeWidth="2"
                strokeLinejoin="round"
                vectorEffect="non-scaling-stroke"
              />
            ))}
            {shown ? (
              <line
                x1={shown.x}
                x2={shown.x}
                y1="0"
                y2="100"
                className="stroke-foreground"
                strokeWidth="1"
                vectorEffect="non-scaling-stroke"
              />
            ) : null}
          </svg>
          {shown ? (
            <div
              role="status"
              data-slot="trend-tip"
              className="pointer-events-none absolute top-1 z-10 grid gap-0.5 rounded-lg border border-border bg-raised px-2 py-1 text-xs shadow-e2"
              style={shown.x > 50 ? { right: `${101 - shown.x}%` } : { left: `${shown.x + 1}%` }}
            >
              <span className="font-medium">
                {`${shortDate(shown.point.taken_at)}${shown.point.release ? ` · ${shown.point.release}` : ''}`}
              </span>
              {BANDS.map((band) => (
                <span key={band.key} className="flex justify-between gap-4">
                  <BandWord band={band} />
                  <span className="font-semibold tabular-nums">{shareOf(band, shown.point)}</span>
                </span>
              ))}
            </div>
          ) : null}
        </div>
        <span />
        <div className="flex justify-between text-xs text-muted-foreground" aria-hidden="true">
          <span>{shortDate(first.taken_at)}</span>
          <span>{shortDate(last.taken_at)}</span>
        </div>
      </div>
      <ul aria-label="Groups now" className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
        {BANDS.map((band) => (
          <li key={band.key} className="flex items-center gap-1.5">
            <BandWord band={band} />
            <span className="font-medium tabular-nums">{shareOf(band, last)}</span>
          </li>
        ))}
      </ul>
      <details className="text-sm">
        <summary className="cursor-pointer py-1 text-muted-foreground hover:text-foreground pointer-coarse:py-3">
          Show as table
        </summary>
        <div className="mt-2 max-h-48 overflow-auto">
          <table className="w-full text-left text-xs tabular-nums">
            <thead className="text-muted-foreground">
              <tr>
                <th className="py-1 pr-1 sm:pr-2 font-medium">Date</th>
                <th className="py-1 pr-1 sm:pr-2 font-medium">Release</th>
                {BANDS.map((band) => (
                  <th key={band.key} className="py-1 pl-1 sm:pl-2 align-bottom text-right font-medium">
                    {band.word}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {[...points].reverse().map(({ point }) => (
                <tr key={point.taken_at} className="border-t border-border">
                  <td className="py-1 pr-1 sm:pr-2 whitespace-nowrap">{shortDate(point.taken_at)}</td>
                  <td className="py-1 pr-1 sm:pr-2">{point.release ?? '–'}</td>
                  {BANDS.map((band) => (
                    <td key={band.key} className="py-1 pl-1 sm:pl-2 text-right">
                      {shareOf(band, point)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </figure>
  )
}
