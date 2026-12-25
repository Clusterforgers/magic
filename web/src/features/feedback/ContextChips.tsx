import { XIcon } from 'lucide-react'
import { STEP_LABEL } from '@/features/table/turnText'
import type { FeedbackContext, FeedbackPage } from '@/protocol/generated'
import type { AtTable } from './store'
import { PAGE_LABEL } from './words'

/** A part of what the page adds, which the writer may leave out. */
export type Part = 'page' | 'version' | 'window' | 'game'

/** What the page knows at the moment of writing. */
export interface Known {
  page: FeedbackPage
  width: number
  height: number
  table: AtTable | null
}

/** The parts there are to add, in words; `without` are the ones the writer took out. */
export function partsOf(known: Known, without: ReadonlySet<Part>): Array<{ part: Part; label: string }> {
  const { table } = known
  const moment =
    table === null
      ? null
      : table.round === null || table.round === 0
        ? 'This game'
        : `Round ${table.round}${table.step === null ? '' : `, ${STEP_LABEL[table.step]}`}`
  return [
    { part: 'page' as const, label: PAGE_LABEL[known.page] },
    ...(moment === null ? [] : [{ part: 'game' as const, label: moment }]),
    { part: 'window' as const, label: `${known.width} × ${known.height}` },
    { part: 'version' as const, label: 'App version' },
  ].filter(({ part }) => !without.has(part))
}

const size = (px: number): number => Math.max(0, Math.min(65_535, Math.round(px)))

/** What is sent of it. Numbers, ids and words of fixed lists only: no address, which can hold a seat's key. */
export function contextOf(known: Known, without: ReadonlySet<Part>): FeedbackContext {
  const game = without.has('game') ? null : known.table
  const sized = !without.has('window')
  return {
    page: without.has('page') ? null : known.page,
    version: !without.has('version'),
    width: sized ? size(known.width) : null,
    height: sized ? size(known.height) : null,
    game: game?.game ?? null,
    turn: game?.turn ?? null,
    step: game?.step ?? null,
  }
}

/** What goes along with the text, each part with a press that leaves it out. */
export function ContextChips({
  known,
  without,
  onLeaveOut,
}: {
  known: Known
  without: ReadonlySet<Part>
  onLeaveOut: (part: Part) => void
}) {
  const parts = partsOf(known, without)
  if (parts.length === 0) return null
  return (
    <div
      role="group"
      aria-label="Sent along"
      className="flex flex-wrap items-center gap-1 text-xs text-muted-foreground"
    >
      <span className="mr-1">Sent along:</span>
      {parts.map(({ part, label }) => (
        <button
          key={part}
          type="button"
          aria-label={`Leave out ${label}`}
          title="Leave this out"
          className="press hit-area relative inline-flex h-6 items-center gap-1 rounded-full border border-border-strong px-2 hover:bg-accent hover:text-foreground pointer-coarse:h-9"
          onClick={() => onLeaveOut(part)}
        >
          {label}
          <XIcon aria-hidden="true" className="size-3" />
        </button>
      ))}
    </div>
  )
}
