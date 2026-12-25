/** The commanders of another seat in its pod column: their names on one line, what casting them costs more, and whether they wait in the command zone. */
import { Crown } from 'lucide-react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { CommanderView, ObjectId } from '@/protocol/generated'
import type { CommanderChip } from './CommanderChips'
import { briefName, shortName } from './commander'
import { LEGAL_RING } from './PodParts'
import { useCardMark, useMarksStore } from './prompt/marks'
import { usePreviewHandlers } from './usePreviewHandlers'

interface OneProps {
  commander: CommanderView
  /** It shares the line with a partner, so it keeps to its first name. */
  brief: boolean
  /** It lies in the command zone. */
  waits: boolean
  tax: CommanderChip | undefined
}

function One({ commander, brief, waits, tax }: OneProps) {
  const name = usePlay((state) => state.objectsById[commander.object]?.name) ?? 'Commander'
  const marks = useMarksStore()
  const { highlight } = useCardMark(commander.object)
  const legal = highlight === 'legal' || highlight === 'selected'
  const handlers = usePreviewHandlers(
    commander.object,
    legal ? (from) => marks.select(commander.object, from) : undefined,
  )
  const words = `${name}, ${waits ? 'in the command zone' : 'not in the command zone'}`
  return (
    <button
      type="button"
      {...handlers}
      data-commander={commander.object}
      data-highlight={legal ? highlight : undefined}
      aria-label={tax === undefined ? words : `${words}. ${tax.words}`}
      title={tax === undefined ? words : tax.words}
      className={cn(
        'relative hit-area flex h-full min-w-0 items-center gap-1 rounded-sm px-0.5 outline-offset-[-2px] outline-primary hover:bg-foreground/10 focus-visible:outline-2',
        waits ? 'text-foreground' : 'text-muted-foreground',
        legal && LEGAL_RING,
      )}
    >
      <span className="line-clamp-1 text-left break-words">{brief ? briefName(name) : shortName(name)}</span>
      {tax === undefined ? null : (
        <span data-slot="commander-tax" className="shrink-0 font-semibold tabular-nums">
          {tax.figure}
        </span>
      )}
    </button>
  )
}

/** The line of a seat's commanders; a name is bright while its card waits in the command zone. */
export function SeatCommander({
  owner,
  commanders,
  zone,
  tax,
}: {
  owner: string
  commanders: readonly CommanderView[]
  /** The cards of the command zone. */
  zone: readonly ObjectId[]
  tax: readonly CommanderChip[]
}) {
  return (
    <div
      role="group"
      aria-label={`${owner}'s commander`}
      data-slot="corner-commander"
      data-zone="command"
      className="flex h-5 min-w-0 shrink-0 items-center gap-1 text-xs pointer-coarse:h-8"
    >
      <Crown aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />
      {commanders.map((commander) => (
        <One
          key={commander.object}
          commander={commander}
          brief={commanders.length > 1}
          waits={zone.includes(commander.object)}
          tax={tax.find((chip) => chip.key === commander.object)}
        />
      ))}
    </div>
  )
}
