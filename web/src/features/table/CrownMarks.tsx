/** The marks beside a seat's name for what only one player holds at a time: the monarch's crown and the initiative. */
import { memo } from 'react'
import { Crown, Flag } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import { cn } from '@/lib/utils'
import { usePlay } from '@/features/game/gameContext'
import type { PlayerId } from '@/protocol/generated'
import { crownFacts } from './standing'
import type { CrownFact } from './standing'
import { WordsMark } from './WordsMark'

const ICON: Record<CrownFact['key'], LucideIcon> = { monarch: Crown, initiative: Flag }

/** A filled badge per designation `seat` holds, named in words; nothing for a seat that holds none. */
export const CrownMarks = memo(function CrownMarks({
  seat,
  owner,
  plain = false,
  word,
}: {
  seat: PlayerId
  owner: string
  /** Inside a tile, which is one button and says the words itself. */
  plain?: boolean
  /** The badge says its word (beside other marks in words) or never does (beside a name); else as its width allows. */
  word?: boolean
}) {
  const turn = usePlay(
    useShallow((state) => ({
      monarch: state.view?.turn.monarch,
      initiative: state.view?.turn.initiative,
    })),
  )
  return crownFacts(
    {
      ...(turn.monarch === undefined ? {} : { monarch: turn.monarch }),
      ...(turn.initiative === undefined ? {} : { initiative: turn.initiative }),
    },
    seat,
    owner,
  ).map((fact) => {
    const Icon = ICON[fact.key]
    return (
      <WordsMark
        key={fact.key}
        words={[fact.detail]}
        slot="crown-mark"
        plain={plain}
        data={{ 'data-crown': fact.key }}
        className="relative hit-area flex h-5 min-w-5 shrink-0 items-center justify-center gap-1 rounded-full bg-primary px-1 text-xs font-semibold text-primary-foreground"
      >
        <Icon aria-hidden="true" className="size-3 shrink-0" strokeWidth={2.5} />
        {/* The word stands where the tile has its width. */}
        <span
          aria-hidden="true"
          data-slot="crown-word"
          className={cn(
            word !== true && 'hidden',
            word === undefined && (plain ? '@min-[13rem]/name:inline' : '@min-[21rem]:inline'),
          )}
        >
          {fact.label}
        </span>
      </WordsMark>
    )
  })
})
