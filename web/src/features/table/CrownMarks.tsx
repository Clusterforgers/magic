/** The marks beside a seat's name for what only one player holds at a time: the monarch's crown and the initiative. */
import { Crown, Flag } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { PlayerId } from '@/protocol/generated'
import { crownFacts } from './standing'
import type { CrownFact } from './standing'
import { WordsMark } from './WordsMark'

const ICON: Record<CrownFact['key'], LucideIcon> = { monarch: Crown, initiative: Flag }

/** A filled badge per designation `seat` holds, named in words; nothing for a seat that holds none. */
export function CrownMarks({
  seat,
  owner,
  plain = false,
}: {
  seat: PlayerId
  owner: string
  /** Inside a tile, which is one button and says the words itself. */
  plain?: boolean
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
        className="grid size-5 shrink-0 place-items-center rounded-full bg-primary text-primary-foreground"
      >
        <Icon aria-hidden="true" className="size-3" strokeWidth={2.5} />
      </WordsMark>
    )
  })
}
