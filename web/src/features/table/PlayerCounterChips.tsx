/** The chips of a seat's pod or tile for the counters on the player: rad, poison, energy, experience and the rest. */
import { Biohazard, Radiation, Sparkles, Ticket, Zap } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { PlayerView } from '@/protocol/generated'
import { DENSITY } from './PodParts'
import type { ChipDensity } from './PodParts'
import { WordsMark } from './WordsMark'
import { counterLines, counterWord, playerCounterChips, playerCounterLabel } from './playerCounters'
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
export function PlayerCounterChips({
  owner,
  player,
  density = 'line',
  harmful,
}: {
  owner: string
  player: Pick<PlayerView, 'counters'>
  density?: ChipDensity
  /** Only the counters that hurt the player, or only the others. */
  harmful: boolean
}) {
  const chips = playerCounterChips(player).filter((chip) => HARMFUL.has(chip.icon) === harmful)
  if (chips.length === 0) return null
  return (
    <>
      {chips.map((chip) => {
        const label = playerCounterLabel(owner, chip)
        const Icon = chip.icon === null ? null : ICON[chip.icon]
        return (
          <WordsMark
            key={chip.key}
            words={counterLines(chip.key)}
            title={label}
            name={label}
            slot="player-counter"
            plain={density === 'tile'}
            data={{
              'data-kind': chip.key,
              'data-terse': Icon === null || density === 'tile' ? undefined : '',
            }}
            className={cn(
              DENSITY[density].chip,
              density !== 'tile' && 'px-1',
              'shrink-0 text-muted-foreground',
            )}
          >
            {Icon === null ? null : (
              <Icon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon)} />
            )}
            {Icon === null && density === 'tile' ? <span aria-hidden="true">{chip.short}</span> : null}
            <span aria-hidden="true" className="tabular-nums">
              {chip.count}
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
}
