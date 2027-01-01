import { Skull } from 'lucide-react'
import { useMemo } from 'react'
import { cn } from '@/lib/utils'
import type { PlayerForecast, PlayerId } from '@/protocol/generated'
import { usePlay } from '@/features/game/gameContext'
import { lifeSharer } from '@/lib/teams'
import { usePlayerOutlook } from './drawn'
import { useBlockPreview } from './forecast'
import { forecastSentences, lifeWords } from './forecastText'
import { useForecastNames } from './useForecastNames'
import './combat.css'

/** Which way the life would go: down (damage), up (lifelink of a blocker) or unchanged. */
export function lifeTrend(outlook: Pick<PlayerForecast, 'life' | 'life_after'>): 'down' | 'up' | 'same' {
  return outlook.life_after < outlook.life ? 'down' : outlook.life_after > outlook.life ? 'up' : 'same'
}

/** The tooltip of the chip: its sentence and then what each attacker would do, one line each. */
function useTip(outlook: PlayerForecast, choice: boolean): string {
  const forecast = useBlockPreview()
  const names = useForecastNames(forecast)
  return useMemo(
    () =>
      [lifeWords(outlook, choice), ...(forecast === null ? [] : forecastSentences(forecast, names))].join(
        '\n',
      ),
    [outlook, choice, forecast, names],
  )
}

/**
 * What combat would do to a seat's life, as a small chip right after the life figure, so the two read as one: "20 → 17".
 * Before the figure the chip read as the damage. It is red for a loss, green for a gain, and a skull on a filled chip when the damage
 * would end the game for it. The pods of a team with one life both say what an attack at either does to it. Nothing when nobody attacks the seat or no forecast holds. A screen reader hears the
 * sentence ("Life would go from 20 to 17"); the tooltip adds the forecast's sentences.
 */
export function LifeForecast({ seat }: { seat: PlayerId }) {
  const mate = usePlay((state) => lifeSharer(state.view?.house_rules?.teams, seat))
  const own = usePlayerOutlook(seat)
  const shared = usePlayerOutlook(mate)
  const outlook = own ?? shared
  if (outlook === null) return null
  return <Chip outlook={outlook} />
}

function Chip({ outlook }: { outlook: PlayerForecast }) {
  const choice = useBlockPreview()?.depends_on_choice === true
  const tip = useTip(outlook, choice)
  const trend = lifeTrend(outlook)
  return (
    <span
      data-slot="life-forecast"
      data-lethal={outlook.lethal || undefined}
      data-trend={trend}
      role="img"
      data-choice={choice || undefined}
      aria-label={lifeWords(outlook, choice)}
      title={tip}
      className={cn(
        'inline-flex h-5 shrink-0 items-center gap-0.5 rounded-full px-1.5 text-xs leading-none font-semibold tabular-nums',
        outlook.lethal
          ? 'bg-(--combat-damage) text-white'
          : trend === 'down'
            ? 'bg-destructive/10 text-destructive'
            : trend === 'up'
              ? 'bg-success/10 text-success'
              : 'bg-muted text-muted-foreground',
      )}
    >
      {outlook.lethal ? <Skull aria-hidden="true" className="size-3" /> : null}
      <span aria-hidden="true">
        → {choice ? '≈' : ''}
        {outlook.life_after}
      </span>
    </span>
  )
}
