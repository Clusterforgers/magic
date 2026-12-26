/** What stands under the table of a replay: the time line, the highlights button and the moments. */
import type { ReactNode } from 'react'
import { InfoIcon } from 'lucide-react'
import type { PlayerId, ReplayMoment } from '@/protocol/generated'
import { MomentStrip } from './MomentStrip'
import { TimeLine } from './TimeLine'
import type { Outline } from './outline'

/** What the page says about the steps themselves. */
export function outlineNotes(outline: Outline): { short: string; long: string }[] {
  const notes = []
  if (outline.rebuilt) {
    notes.push({
      short: 'Rebuilt',
      long: 'These steps were made after the game, with today’s cards. Small things may look different.',
    })
  }
  if (outline.cutShort !== null) {
    notes.push({
      short: 'Ends early',
      long: outline.cutShort,
    })
  }
  return notes
}

/** A note about the steps, its reason one press or hover away. */
function Note({ short, long }: { short: string; long: string }) {
  return (
    <details data-slot="replay-note" name="replay-note" className="shrink-0">
      <summary
        title={long}
        className="flex h-10 cursor-pointer list-none items-center gap-1.5 rounded-md border border-dashed px-2 text-sm hover:bg-accent pointer-coarse:h-11"
      >
        <InfoIcon aria-hidden="true" className="size-4 text-muted-foreground" />
        {short}
      </summary>
      <p className="absolute inset-x-2 bottom-full z-20 mb-1 sm:right-auto sm:w-96 rounded-lg border bg-popover p-3 text-sm text-popover-foreground shadow-e2">
        {long}
      </p>
    </details>
  )
}

export interface FootProps {
  outline: Outline
  index: number
  /** Whether it stands on a phone. */
  narrow: boolean
  now: ReplayMoment | undefined
  nameOf: (seat: PlayerId) => string
  textOf: (moment: ReplayMoment) => string
  linkOf: (moment: ReplayMoment) => string
  onStep: (step: number) => void
  onMoment: (moment: ReplayMoment) => void
  /** The highlights button. */
  highlights: ReactNode
  /** The way back to the table for the player who just finished this game; none for anybody else. */
  again: ReactNode
  /** What loads or failed to, over the line. */
  status: ReactNode
}

/** The time line with what loads or failed over it. */
export function Line({ outline, index, narrow, nameOf, textOf, onStep, onMoment, status }: FootProps) {
  return (
    <div className="relative flex min-w-0 px-3">
      <TimeLine
        outline={outline}
        index={index}
        narrow={narrow}
        nameOf={nameOf}
        textOf={textOf}
        onStep={onStep}
        onMoment={onMoment}
      />
      {status}
    </div>
  )
}

/** The highlights button, the notes and the moments in one row. */
export function MomentRow({ outline, now, nameOf, textOf, linkOf, onMoment, highlights, again }: FootProps) {
  const notes = outlineNotes(outline)
  if (outline.moments.length === 0 && notes.length === 0 && again === null) return null
  return (
    <div className="relative flex min-w-0 items-center gap-1.5 px-2">
      {outline.moments.length === 0 ? null : highlights}
      {notes.map((note) => (
        <Note key={note.short} {...note} />
      ))}
      {outline.moments.length === 0 ? null : (
        <MomentStrip
          outline={outline}
          now={now}
          nameOf={nameOf}
          textOf={textOf}
          linkOf={linkOf}
          onMoment={onMoment}
        />
      )}
      {again === null ? null : <span className="ml-auto flex min-w-0 shrink-0">{again}</span>}
    </div>
  )
}
