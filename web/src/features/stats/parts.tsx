/** Pieces the stats pages share: the awards of a game, the records, a pair's bars and a style's scale. */
import { Link } from '@tanstack/react-router'
import { ChevronRightIcon, CirclePlayIcon, MedalIcon } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { timeSince } from '@/lib/timeSince'
import { cn } from '@/lib/utils'
import type { StatsRecord, StyleValue } from '@/protocol/generated'
import type { Award } from './awards'
import { placeText, sideOf, STYLES, sureText } from './styles'
import { isKnownRecord, momentOf, RECORDS, recordText } from './words'

/** The awards of one game, each with who got it and what for. */
export function AwardList({
  awards,
  nameOf,
}: {
  awards: readonly Award[]
  nameOf: (seat: number) => string
}) {
  return (
    <ul aria-label="Awards of this game" className="grid gap-2 sm:auto-cols-fr sm:grid-flow-col">
      {awards.map((award) => (
        <li key={award.id} className="flex gap-3 rounded-lg border px-3 py-2 text-sm">
          <MedalIcon aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-primary" />
          <div className="min-w-0">
            <p className="font-semibold">
              {award.title}: {nameOf(award.seat)}
            </p>
            <p className="text-muted-foreground">{award.text}</p>
          </div>
        </li>
      ))}
    </ul>
  )
}

/** Records shown before the rest is asked for. */
export const RECORDS_FIRST = 6

/** The records of the circle, each a link to the replay of its game, at the moment it was made where a moment tells of it; past the first few they wait behind a button. */
export function RecordList({ records, now }: { records: readonly StatsRecord[]; now: number }) {
  const [all, setAll] = useState(false)
  const known = records.filter(isKnownRecord)
  return (
    <>
      <ul className="surface grid overflow-hidden sm:grid-cols-2 lg:grid-cols-3">
        {(all ? known : known.slice(0, RECORDS_FIRST)).map((record) => (
          <li key={record.key} className="-mr-px -mb-px border-r border-b">
            <Link
              to="/replay/$gameId"
              params={{ gameId: record.game }}
              search={momentOf(record)}
              className="flex h-full items-center gap-3 px-4 py-2 text-sm hover:bg-accent focus-visible:-outline-offset-2"
            >
              <span className="grid min-w-0 flex-1">
                <span className="text-muted-foreground">{RECORDS[record.key].title}</span>
                <span className="text-base font-semibold">{recordText(record)}</span>
                <span>
                  {RECORDS[record.key].table === true ? 'The whole table' : record.holder}
                  <span className="text-muted-foreground">, {timeSince(record.date, now)}</span>
                </span>
                <span className="sr-only">
                  {momentOf(record).moment === undefined ? 'Watch the replay' : 'Watch the moment'}
                </span>
              </span>
              {momentOf(record).moment === undefined ? (
                <ChevronRightIcon aria-hidden="true" className="size-5 shrink-0 text-muted-foreground" />
              ) : (
                <CirclePlayIcon aria-hidden="true" className="size-5 shrink-0 text-primary" />
              )}
            </Link>
          </li>
        ))}
      </ul>
      {known.length <= RECORDS_FIRST ? null : (
        <Button
          variant="outline"
          aria-expanded={all}
          className="justify-self-start"
          onClick={() => setAll((open) => !open)}
        >
          {all ? 'Show fewer records' : `Show all ${known.length} records`}
        </Button>
      )}
    </>
  )
}

/** Two numbers against each other: a bar to each side of the words, the larger one full. */
export function VersusRow({ label, left, right }: { label: string; left: number; right: number }) {
  const most = Math.max(left, right, 1)
  const share = (value: number): string => `${(value / most) * 100}%`
  return (
    <tr>
      <td className="w-1/2 py-2 text-right">
        <span className="flex items-center justify-end gap-2">
          <span className={cn('tabular-nums', left >= right ? 'font-bold' : 'text-muted-foreground')}>
            {left}
          </span>
          <span aria-hidden="true" className="flex h-3 w-3/5 justify-end">
            <span className="rounded-l-sm bg-primary" style={{ width: share(left) }} />
          </span>
        </span>
      </td>
      <th scope="row" className="w-36 min-w-28 px-2 py-2 text-center text-xs font-medium">
        {label}
      </th>
      <td className="w-1/2 py-2">
        <span className="flex items-center gap-2">
          <span aria-hidden="true" className="flex h-3 w-3/5">
            <span className="rounded-r-sm bg-turn-them" style={{ width: share(right) }} />
          </span>
          <span className={cn('tabular-nums', right >= left ? 'font-bold' : 'text-muted-foreground')}>
            {right}
          </span>
        </span>
      </td>
    </tr>
  )
}

/** A place between two poles: the scale with a mark, hollow while it is a first guess, and the same in words. */
export function StyleScale({ axis }: { axis: StyleValue }) {
  const { left, right } = STYLES[axis.key]
  const side = sideOf(axis.value)
  const pole = (mine: boolean): string => (mine ? 'font-semibold' : 'text-muted-foreground')
  return (
    <li data-style={axis.key} className="grid gap-1">
      <div aria-hidden="true" className="flex justify-between gap-4 text-sm">
        <span className={pole(side < 0)}>{left}</span>
        <span className={cn('text-right', pole(side > 0))}>{right}</span>
      </div>
      <div aria-hidden="true" className="relative mx-2 h-4">
        <span className="absolute inset-x-0 top-1/2 h-1 -translate-y-1/2 rounded-full bg-muted" />
        <span className="absolute top-1/2 left-1/2 h-3 w-px -translate-y-1/2 bg-border-strong" />
        <span
          className={cn(
            'absolute top-1/2 size-4 -translate-1/2 rounded-full border-2 border-primary',
            side === 0 || axis.sure >= 40 ? 'bg-primary' : 'bg-surface',
          )}
          style={{ left: `${50 + axis.value / 2}%` }}
        />
      </div>
      <p className="text-xs text-muted-foreground">
        {side === 0 ? null : <span className="sr-only">{placeText(axis)}. </span>}
        {sureText(axis)}
      </p>
    </li>
  )
}
