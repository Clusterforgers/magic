/** The chips of a seat's pod or tile for the counters on the player: rad, poison, energy, experience and the rest. */
import { memo } from 'react'
import { Biohazard, Radiation, Sparkles, Ticket, Zap } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { PlayerView } from '@/protocol/generated'
import { DENSITY, LEVEL_TONE } from './PodParts'
import type { ChipDensity } from './PodParts'
import { WordsMark } from './WordsMark'
import {
  counterLines,
  counterWord,
  playerCounterChips,
  playerCounterLabel,
  poisonFacts,
  poisonLine,
} from './playerCounters'
import { usePlay } from '@/features/game/gameContext'
import { useStable } from './useStable'
import type { PlayerCounterIcon } from './playerCounters'

const ICON: Record<PlayerCounterIcon, LucideIcon> = {
  poison: Biohazard,
  rad: Radiation,
  energy: Zap,
  experience: Sparkles,
  ticket: Ticket,
}

/** The counters that hurt or kill the player who has them: they stand with the threats at the head of a pod. */
const HARMFUL: ReadonlySet<PlayerCounterIcon | null> = new Set<PlayerCounterIcon | null>(['poison', 'rad'])

/** One chip per kind of counter on the player, an icon (or a short label) and the count, each named in words; nothing without counters. */
export const PlayerCounterChips = memo(function PlayerCounterChips({
  owner,
  player,
  density = 'line',
  harmful,
}: {
  owner: string
  player: Pick<PlayerView, 'counters' | 'seat'>
  density?: ChipDensity
  /** Only the counters that hurt the player, or only the others. */
  harmful: boolean
}) {
  const chips = playerCounterChips(player).filter((chip) => HARMFUL.has(chip.icon) === harmful)
  const poison = usePlay(useStable((state) => poisonFacts(state.view, player.seat)))
  if (chips.length === 0) return null
  return (
    <>
      {chips.map((chip) => {
        const label = playerCounterLabel(owner, chip)
        const Icon = chip.icon === null ? null : ICON[chip.icon]
        // Poison ends the game at a number, as commander damage does: it says how far it is and warns in the same tones.
        const deadly = chip.icon === 'poison' ? poison : null
        const near = deadly !== null && deadly.level !== 'plain'
        return (
          <WordsMark
            key={chip.key}
            words={deadly === null ? counterLines(chip.key) : [poisonLine(deadly)]}
            title={label}
            name={label}
            slot="player-counter"
            plain={density === 'tile'}
            data={{
              'data-kind': chip.key,
              'data-level': deadly?.level,
              'data-give': deadly?.level === 'danger' ? '-2' : undefined,
              'data-terse': Icon === null || density === 'tile' ? undefined : '',
            }}
            className={cn(
              DENSITY[density].chip,
              density !== 'tile' && 'px-1',
              'shrink-0',
              near ? cn('rounded px-0.5 font-semibold', LEVEL_TONE[deadly.level]) : 'text-muted-foreground',
            )}
          >
            {Icon === null ? null : (
              <Icon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
            )}
            {Icon === null && density === 'tile' ? <span aria-hidden="true">{chip.short}</span> : null}
            <span aria-hidden="true" className="tabular-nums">
              {deadly === null ? chip.count : `${deadly.count}/${deadly.limit}`}
            </span>
            {density === 'tile' ? null : (
              <span aria-hidden="true" data-words={Icon === null ? undefined : ''}>
                {' '}
                {counterWord(chip.key, chip.count)}
              </span>
            )}
          </WordsMark>
        )
      })}
    </>
  )
})
