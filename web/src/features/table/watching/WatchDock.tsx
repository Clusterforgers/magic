import { useContext } from 'react'
import { EyeIcon, EyeOffIcon } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { StackNote } from '../StackNote'
import { HomeSlotsContext } from '../prompt/useDecisionHome'
import { useSeatNamer } from '../names'
import { SeatDot } from '../PodParts'
import { useCoarsePointer } from '../useCoarsePointer'
import { hidesHand, useWatchFrom } from './useWatching'
import type { Watching } from './useWatching'
import { MOST_KEYS, useWatchKeys } from './useWatchKeys'

/** The most sides one row of a phone's dock shows whole. */
const PHONE_SIDES = 3

const NO_SEATS: readonly PlayerId[] = []

/** What a spectator sees from their side, in one line. */
function sightWords({ side, tableOnly, out }: Watching, name: string, hidden: boolean): string {
  if (tableOnly) return 'You have had a seat in this game, so every hand stays hidden.'
  if (side === null && out) return 'Watch from a side to see that hand.'
  if (side === null) return 'Every hand stays hidden from here.'
  return hidden ? `Only ${name} sees their cards.` : `You see ${name}'s hand.`
}

interface SideButtonProps {
  label: string
  /** Its spoken name. */
  words: string
  chosen: boolean
  onPick: () => void
  /** The key that does the same, where there is a keyboard. */
  hint?: number
  seat?: PlayerId
  hidden?: boolean
}

function SideButton({ label, words, chosen, onPick, hint, seat, hidden = false }: SideButtonProps) {
  return (
    <Button
      size="sm"
      variant={chosen ? 'default' : 'outline'}
      aria-pressed={chosen}
      aria-label={words}
      {...(hint === undefined ? {} : { 'aria-keyshortcuts': `${hint}` })}
      title={hint === undefined ? words : `${words} (${hint})`}
      onClick={onPick}
      className="min-w-0 justify-start gap-1.5 px-2 pointer-fine:h-7 pointer-fine:gap-1 pointer-fine:px-1.5 [@media(max-height:30rem)]:max-w-40 [@media(max-height:30rem)]:shrink-0"
    >
      {seat === undefined ? null : <SeatDot seat={seat} className={cn(chosen && 'ring-1 ring-current')} />}
      <span className="min-w-0 truncate">{label}</span>
      {hidden ? (
        <EyeOffIcon aria-hidden="true" data-slot="hand-hidden" className="ml-auto opacity-80" />
      ) : null}
      {/* The crossed eye takes the hint's place, so a name keeps its room; the button's title still names the key. */}
      {hint === undefined || hidden ? null : (
        // Drawn, not text: the button's name says the side, and the shortcut is told apart.
        <span
          aria-hidden="true"
          data-hint={hint}
          className="ml-auto text-xs opacity-75 before:content-[attr(data-hint)]"
        />
      )}
    </Button>
  )
}

/**
 * What stands where a player has the pass controls, for a spectator of a running game: beside whom they sit, what they
 * see from there, the table's own side beside it, and one button for each player's. The keys 1 to 9 and 0 do the
 * same. A player who is out with their team has the same dock and chooses among those who still play. An account that holds or held a seat of the game reads why it has no side to choose.
 */
export function WatchDock({ watching }: { watching: Watching }) {
  const { side, tableOnly, out } = watching
  const namer = useSeatNamer()
  const go = useWatchFrom()
  const phone = useContext(HomeSlotsContext)?.phone === true
  const coarse = useCoarsePointer()
  // A player who is out has no hand left to look at, so nobody who left the game with them is a side.
  const seats = usePlay(
    useShallow(
      (state) =>
        state.view?.players.filter((player) => !out || player.lost === null).map((player) => player.seat) ??
        NO_SEATS,
    ),
  )
  const hiding = usePlay(useShallow((state) => seats.filter((seat) => hidesHand(state, seat))))
  useWatchKeys(tableOnly ? NO_SEATS : seats, go)
  const name = side === null ? '' : namer(side)
  const hidden = side !== null && hiding.includes(side)
  const Icon = side === null || hidden ? EyeOffIcon : EyeIcon
  return (
    <div
      data-slot="watching"
      {...(tableOnly ? {} : { role: 'group', 'aria-label': 'Watch from' })}
      className="flex h-full min-h-0 flex-col justify-center gap-1.5 px-3 py-1 max-sm:justify-start max-sm:gap-1.5 max-sm:py-1.5"
    >
      <div className="flex shrink-0 items-center gap-2">
        <div className="min-w-0 flex-1" role="status">
          <p className="flex min-w-0 items-center gap-2 text-sm font-semibold">
            <Icon aria-hidden="true" className="size-4 shrink-0 text-primary" />
            <span className="truncate">
              {side === null
                ? out
                  ? 'You are out of the game'
                  : 'Watching the table'
                : `Watching from ${name}'s side`}
            </span>
          </p>
          {/* One line in a low window, or a long name pushes the buttons of the sides out of the dock. */}
          <p
            title={sightWords(watching, name, hidden)}
            className="text-xs text-pretty text-muted-foreground [@media(max-height:30rem)]:truncate"
          >
            {sightWords(watching, name, hidden)}
          </p>
        </div>
        {tableOnly ? null : (
          <SideButton
            label="Table"
            words="Watch the table, no hand"
            chosen={side === null}
            onPick={() => go(null)}
            {...(coarse ? {} : { hint: 0 })}
          />
        )}
      </div>
      {tableOnly ? null : (
        <div
          className={cn(
            'grid min-h-0 grid-cols-[repeat(auto-fit,minmax(5rem,1fr))] gap-1 overflow-y-auto pointer-coarse:grid-cols-[repeat(auto-fit,minmax(6.5rem,1fr))] pointer-coarse:gap-1.5 [@media(max-height:30rem)]:flex [@media(max-height:30rem)]:overflow-x-auto',
            // A phone keeps the line under them for the note on the stack: more sides than its row holds scroll sideways.
            phone && seats.length > PHONE_SIDES && 'flex shrink-0 overflow-x-auto [&>button]:shrink-0',
          )}
        >
          {seats.map((seat, at) => (
            <SideButton
              key={seat}
              seat={seat}
              label={namer(seat)}
              words={
                hiding.includes(seat)
                  ? `Watch from ${namer(seat)}'s side, hand hidden`
                  : `Watch from ${namer(seat)}'s side`
              }
              chosen={side === seat}
              hidden={hiding.includes(seat)}
              onPick={() => go(seat)}
              {...(coarse || at >= MOST_KEYS ? {} : { hint: at + 1 })}
            />
          ))}
        </div>
      )}
      {phone ? <StackNote /> : null}
    </div>
  )
}
