import { EyeIcon, EyeOffIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { useGame, usePlay } from '@/features/game/gameContext'
import { useSeatNamer } from './names'
import { teamIsOut } from './selectors'
import { ShowHandSwitch } from './watching/ShowHandSwitch'
import { answerNotice } from './watching/watchedStore'
import { watchingText, whereWatches } from './watching/watcherWords'

/**
 * For a player, who watches the game: an eye with their number in the top bar, struck through while this player's hand
 * is hidden. A press names each spectator with the side they watch from and holds the switch "Spectators see my hand".
 * Nothing while nobody watches, and nothing for a spectator or a player who is out.
 */
export function SpectatorCount({ compact = false }: { compact?: boolean }) {
  const { game } = useGame()
  const name = useSeatNamer()
  const watchers = usePlay((state) => state.watchers)
  const spectator = usePlay((state) => state.view?.spectator === true || teamIsOut(state))
  const seat = usePlay((state) => state.seat)
  const hidden = usePlay((state) => state.handHidden)
  if (spectator || watchers.length === 0) return null
  const words = watchingText(watchers.length)
  const Icon = hidden ? EyeOffIcon : EyeIcon
  return (
    <Popover onOpenChange={(open) => (open ? answerNotice(game) : undefined)}>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size={compact ? 'xs' : 'sm'}
            data-slot="spectator-count"
            aria-label={`${words}. Your hand is ${hidden ? 'hidden from' : 'open to'} spectators`}
            title={words}
            className="gap-1 px-1.5 tabular-nums pointer-coarse:min-w-11"
          />
        }
      >
        <Icon aria-hidden="true" />
        {watchers.length}
      </PopoverTrigger>
      <PopoverContent>
        <PopoverTitle>{words}</PopoverTitle>
        <ul className="grid max-h-48 gap-1 overflow-y-auto text-sm">
          {watchers.map((watcher, at) => (
            <li key={`${watcher.name}-${at}`} className="flex min-w-0 items-baseline justify-between gap-3">
              <span className="min-w-0 truncate font-medium">{watcher.name}</span>
              <span className="shrink-0 text-xs text-muted-foreground">
                {whereWatches(watcher, seat, name)}
              </span>
            </li>
          ))}
        </ul>
        <div className="border-t pt-3">
          <ShowHandSwitch />
        </div>
      </PopoverContent>
    </Popover>
  )
}
