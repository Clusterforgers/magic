/** The chip of a seat's pod that says its Ring level and Ring-bearer. */
import { Circle } from 'lucide-react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerView } from '@/protocol/generated'
import { DENSITY } from './PodParts'
import type { ChipDensity } from './PodParts'
import { ringLines, ringWords } from './ring'
import { WordsMark } from './WordsMark'

/** "Ring 2" with the bearer's name and what each level gives it in its words; nothing while the Ring has not tempted the seat. */
export function RingChip({
  owner,
  player,
  density = 'line',
}: {
  owner: string
  player: PlayerView
  density?: ChipDensity
}) {
  const bearer = usePlay((state) =>
    player.ring_bearer === undefined ? undefined : state.objectsById[player.ring_bearer]?.name,
  )
  if (player.ring_level === undefined) return null
  const words = ringWords(owner, player.ring_level, bearer)
  return (
    <WordsMark
      words={ringLines(player.ring_level)}
      title={words}
      name={words}
      slot="ring"
      plain={density === 'tile'}
      className={cn(DENSITY[density].chip, 'text-muted-foreground')}
    >
      <Circle aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
      <span aria-hidden="true" className="tabular-nums">
        {player.ring_level}
      </span>
    </WordsMark>
  )
}
