import { FastForwardIcon } from 'lucide-react'
import { useEffect } from 'react'
import { Button } from '@/components/ui/button'
import type { CardActionProps } from '@/features/table/tableOptions'
import type { ObjectId } from '@/protocol/generated'
import { useReplayWalk } from './replayContext'
import type { ReplayWalk } from './replayContext'

/** The button of a pinned card's preview that goes on to the next step in which the card does something. */
export function NextAction({ id, pinned, done }: CardActionProps) {
  const walk = useReplayWalk()
  const look = walk?.look
  useEffect(() => {
    look?.(id)
    return () => look?.(null)
  }, [look, id])
  return pinned && walk !== null ? <NextButton walk={walk} id={id} done={done} /> : null
}

function NextButton({ walk, id, done }: { walk: ReplayWalk; id: ObjectId; done: () => void }) {
  const next = walk.nextOf(id)
  return (
    <Button
      variant="outline"
      size="sm"
      data-slot="replay-next-action"
      className="justify-self-start"
      disabled={typeof next !== 'number'}
      onClick={() => {
        if (typeof next !== 'number') return
        done()
        walk.go(next)
      }}
    >
      <FastForwardIcon aria-hidden="true" />
      {next === 'loading'
        ? 'Loading later steps…'
        : next === null
          ? 'Does nothing more'
          : 'Go to its next action'}
    </Button>
  )
}
