import { useSeatAnchor } from '@/features/learn/seatAnchors'
import { memo, useRef } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { LifeFx } from './fx/LifeFx'
import { LiveManaPool } from './LiveManaPool'
import { SeatMana } from './SeatMana'
import { useSeatNamer, useVoicedNamer } from './names'
import { speak } from './speech'
import { CrownMarks } from './CrownMarks'
import { DamageChips, TaxChips, nearLethal, useCommanderChips } from './CommanderChips'
import { useEnchantChips } from './enchantChips'
import { EnchantChips } from './EnchantChips'
import { BankMark } from './BankMark'
import {
  ACTIVE_EDGE,
  NAME_PLATE,
  TURN_PLATE,
  AwayMark,
  CountChip,
  PriorityDot,
  signRoom,
  SEAT_EDGE,
  SeatDot,
  seatHueStyle,
} from './PodParts'
import {
  chipZones,
  libraryLevel,
  lifeFigure,
  podCounts,
  podState,
  priorityName,
  showsPriorityDot,
  tileName,
} from './podFigures'
import type { ZoneKey } from './podFigures'
import { useRowFit } from './PodRow'
import { PlayerCounterChips } from './PlayerCounterChips'
import { playerCounterChips, poisonFacts } from './playerCounters'
import { RevealedFigure } from './RevealedChip'
import { revealedLabel, revealedOf } from './revealed'
import { useNewCount } from './useLinks'
import { exileOf, holdsPriority, isActiveSeat } from './selectors'
import { BlessingWord, PlayerEffectChips } from './PlayerEffectChips'
import { seatEffects } from './playerEffects'
import { useStable } from './useStable'
import { useKeepInView } from './useKeepInView'
import { defenderOutline, useDefender } from './combat/defender'
import { AttackBadges } from './combat/AttackBadges'
import { ATTACKED_EDGE, attackedSeat, useAttacked } from './combat/attacked'
import { LifeForecast } from './combat/LifeForecast'
import { WalkerForecast } from './combat/WalkerForecast'
import { SeatForecast } from './fx/ForecastBadge'
import { TurnTimeMark } from './TurnTimeMark'
import { TeamBadge } from '@/components/TeamBadge'
import { memberNames, teamLabel } from '@/lib/teams'
import { useSeatTeam } from './teamLife'
import { BossChip, SpiritMark } from './campaign/CampaignMarks'
import { ArrowDown, GhostIcon } from 'lucide-react'
import { useWaitedOn, WaitingMark } from './WaitingMark'
import { waitingMarkText } from './waitingMarkText'
import { useIsReplay } from './tableOptions'
import { useZoneChips } from './useZoneChips'
import { describeLoss } from '@/features/game/outcome'
import { usePlayer } from './usePlayer'
import { SeatOut } from './SeatOut'

/** The width of the "+N" at the end of a tile's figures in px (`min-w-7`): it is no button of its own. */
const TILE_MORE_PX = 28

/** The piles whose chips stand at the head of a board without a pod. */
const LISTED_BELOW: readonly ZoneKey[] = ['graveyard', 'exile', 'command', 'satchel']

interface SeatTileProps {
  seat: PlayerId
  /** This is the opponent shown large. */
  focused: boolean
  /** Called with the seat when the tile is clicked, or activated with Enter or Space. */
  onFocusSeat: (seat: PlayerId) => void
  /** The board under the tile has the pod's zone chips of its own (`BoardZones`): the tile does not count those piles again. */
  zonesBelow?: boolean
  /** Those chips stand beside this very tile, so it leaves out the hand and the library too where they have a chip. */
  zonesBeside?: boolean
  /** The library has a button of its own right beside the tile (`TileLibrary`), which counts it. */
  libraryBeside?: boolean
  /** The seat's own pod stands under the tiles and has all its figures: the tile says so instead of repeating them. */
  podBelow?: boolean
  /** One line: the name row only, its figures left to the spoken name and the board a press opens. */
  line?: boolean
}

/**
 * A compact stand-in for an opponent in focus mode, two lines high: the seat's dot, name and life, then the chips of its
 * zones and the mana floating. A press shows that seat's board large. The marks of the turn (`data-state`) are carried
 * like a pod's: the active seat has its name on a plate and a 3 px edge inside the tile, and a seat that holds priority without the turn has a
 * dot beside its name. The chips are not buttons, as a tile has no button of its own inside; a press on a relic
 * or an emblem still opens its card.
 */
export const SeatTile = memo(function SeatTile({
  seat,
  focused,
  onFocusSeat,
  zonesBelow = false,
  zonesBeside = false,
  libraryBeside = false,
  podBelow = false,
  line = false,
}: SeatTileProps) {
  const coach = useSeatAnchor(seat, 'pod')
  const namer = useSeatNamer()
  const voicedName = useVoicedNamer()
  const name = namer(seat)
  const button = useRef<HTMLButtonElement>(null)
  // A strip of a phone holds two tiles: a declared attack shows the player it is aimed at, then the strip goes back.
  const struck = usePlay(attackedSeat)
  useKeepInView(button, struck === null ? focused : struck === seat)
  const figures = useRef<HTMLSpanElement>(null)
  const { count: more } = useRowFit(figures, 1, TILE_MORE_PX)
  const player = usePlayer(seat)
  const exile = usePlay((state) => exileOf(state, seat).length)
  const chipped = useZoneChips(seat)
  const flags = usePlay(
    useShallow((state) => ({
      active: isActiveSeat(state, seat),
      priority: holdsPriority(state, seat),
    })),
  )
  const chips = useCommanderChips(seat)
  const enchants = useEnchantChips(seat)
  const defender = useDefender(seat)
  const attacked = useAttacked(seat)
  const waited = useWaitedOn(seat)
  const team = useSeatTeam(seat)
  const effects = usePlay(
    useStable((state) => (player === undefined ? [] : seatEffects(player, state.objectsById, name, namer))),
  )
  // The board a press opens has permanents the viewer has not seen in a turn of their own.
  const came = useNewCount(seat)
  const poison = usePlay(useStable((state) => poisonFacts(state.view, seat)))
  // The tile is one button, so its name carries the mark's words too.
  const replay = useIsReplay()
  const waiting = usePlay((state) => (replay ? null : waitingMarkText(state, seat, namer)))
  if (player === undefined) return null
  const eliminated = player.lost !== null
  const away = !eliminated && !player.connected
  const chip = team?.badge === true || player.boss !== undefined || player.spirit === true
  const signs = signRoom(name, away, chip)
  const counts = podCounts(player, exile)
  // The commander damage that is close to killing the seat leads its figures.
  const threats = nearLethal(chips.damage)
  const shown = revealedOf(player).all
  const zones = chipZones(counts).filter((zone) => !(zonesBelow && LISTED_BELOW.includes(zone)))
  const zone = (one: ZoneKey) => <CountChip key={one} zone={one} count={counts[one]} density="tile" />
  const low = libraryLevel(counts.library, player.lost !== null) !== 'plain'
  // Two ways to lose are both worth more than the name of one commander, which the list of the pod says.
  const manyDeaths = threats.length > 1 || low || poison?.level === 'warn' || poison?.level === 'danger'
  const deaths = threats.length + (poison?.level === 'danger' ? 1 : 0)
  const harmful = <PlayerCounterChips owner={name} player={player} density="tile" harmful />
  return (
    <button
      ref={button}
      type="button"
      data-variant="tile"
      data-line={line || undefined}
      style={seatHueStyle(seat)}
      data-tile-seat={seat}
      {...coach}
      data-keep-clear="pod"
      data-team={team?.team}
      data-away={away || undefined}
      data-boss={player.boss ? true : undefined}
      data-spirit={player.spirit ? true : undefined}
      data-state={podState(flags.active, flags.priority)}
      aria-current={focused || undefined}
      aria-label={
        tileName({
          name,
          life: player.life,
          ...(team === null
            ? {}
            : {
                team: {
                  label: teamLabel(team.team),
                  ...(team.life === 'own' ? {} : { sharedWith: memberNames(team.mates) }),
                },
              }),
          counts,
          active: flags.active,
          priority: flags.priority,
          eliminated,
          away,
          came: focused ? 0 : came,
          focused,
          commander: [...chips.tax, ...chips.damage].map((chip) => chip.words),
          enchanted: enchants.map((chip) => chip.words),
          counters: playerCounterChips(player).map((chip) => chip.words),
          effects: effects.map((effect) => effect.label),
          revealed: shown.length === 0 ? undefined : revealedLabel(shown.length).toLowerCase(),
        }) +
        (defender.state === 'chosen'
          ? ', your attackers go here'
          : defender.state === 'candidate'
            ? ', may be attacked'
            : '') +
        (waiting === null ? '' : `, w${waiting.slice(1)}`)
      }
      data-defender={defender.state}
      data-seat-tile={seat}
      data-attacked={attacked || undefined}
      onClick={() => {
        // While an attack is aimed the tile is a defender too: the click attacks the seat and shows its board.
        if (defender.state !== undefined) defender.pick()
        onFocusSeat(seat)
      }}
      className={cn(
        libraryBeside ? 'min-w-0' : line ? 'min-w-32' : 'min-w-44',
        '@container/tile relative grid h-full flex-1 grid-cols-[minmax(0,1fr)] content-center gap-0.5 overflow-hidden plaque rounded-lg px-2 py-0.5 text-left text-xs ring-1 ring-foreground/10 outline-none hover:brightness-125 focus-visible:ring-3 focus-visible:ring-foreground',
        focused && 'ring-2 ring-primary',
        attacked && ATTACKED_EDGE,
        eliminated && 'border-l-4 border-destructive',
        player.boss ? 'border-t-2 border-boss' : SEAT_EDGE,
        flags.active && ACTIVE_EDGE,
        defenderOutline(defender.state),
      )}
    >
      <span className="flex h-6 items-center justify-between gap-2">
        {/* What does not fit is cut inside the name's side, never drawn under the life figures beside it. */}
        <span
          data-slot="tile-name-row"
          className="@container/name -ml-1 flex min-w-0 flex-1 items-center gap-1.5 overflow-hidden pl-1"
        >
          <span
            data-slot="name-plate"
            className={cn(
              NAME_PLATE,
              name.length > 3 ? 'min-w-14' : 'shrink-0',
              flags.active && TURN_PLATE.them,
            )}
          >
            <SeatDot seat={seat} className={flags.active ? 'ring-1 ring-current' : undefined} />
            <span className="min-w-0 truncate text-sm font-semibold">{name}</span>
          </span>
          {team === null || !team.badge ? null : <TeamBadge team={team.team} size="mini" />}
          {player.boss ? <BossChip compact /> : null}
          {player.spirit ? <SpiritMark compact /> : null}
          {/* The waiting mark says more than the dot, so a seat wears one of the two. */}
          {showsPriorityDot(flags.active, flags.priority) && (attacked || waited === null) ? (
            <PriorityDot label={priorityName(name, false)} room={signs} />
          ) : null}
          <CrownMarks seat={seat} owner={name} plain />
          <BlessingWord player={player} />
          {away ? <AwayMark /> : null}
          {/* Beside the attacks at the seat its name keeps the room; the strip says whom the game waits for. */}
          {attacked ? null : <WaitingMark seat={seat} room={signs} />}
        </span>
        <span className="flex shrink-0 items-center gap-1">
          <AttackBadges seat={seat} />
          <SeatForecast seat={seat} />
          <WalkerForecast seat={seat} short />
          {eliminated ? (
            <SeatOut as="span" seat={seat} className="text-lg leading-6 font-semibold" />
          ) : (
            <LifeFx
              seat={seat}
              className={cn(
                'text-xl leading-6 font-semibold tabular-nums',
                // The teammate's tile shows the shared total quieter: the team's first seat carries it.
                team?.life === 'teammate' && 'text-base text-muted-foreground',
                player.life <= 5 && 'text-destructive',
              )}
            >
              {team?.life === 'teammate' ? (
                <span className="mr-1 hidden text-xs font-medium @min-[13rem]/tile:inline">shared</span>
              ) : null}
              {player.spirit ? (
                <GhostIcon aria-hidden="true" className="mr-1 inline size-4 text-spirit" />
              ) : null}
              {lifeFigure(player.life).text}
            </LifeFx>
          )}
          <LifeForecast seat={seat} />
        </span>
      </span>
      {/* What does not fit is not drawn and the "+N" at the end counts it; the spoken name has it all. */}
      <span data-slot="tile-row" className={cn('relative block h-5', line && 'hidden')}>
        <span
          ref={figures}
          data-slot="tile-figures"
          className="flex h-5 items-center gap-x-1 overflow-hidden whitespace-nowrap text-muted-foreground *:h-5 *:shrink-0"
        >
          {podBelow ? (
            <span aria-hidden="true" data-slot="tile-below" className="flex items-center gap-1">
              <ArrowDown className="size-3.5" />
              Shown below
            </span>
          ) : (
            <>
              {player.lost === null ? (
                <DamageChips chips={threats} density="tile" terse={manyDeaths || (came > 0 && !focused)} />
              ) : (
                <span className="text-destructive">
                  {speak(describeLoss(player.lost, player.fall, { seat, name: voicedName }))}
                </span>
              )}
              {/* What may end its game, then what the seat holds back: its hand, its other poison, what binds it, what it could pay. */}
              {poison?.level === 'danger' ? harmful : null}
              {low && !libraryBeside ? zone('library') : null}
              {came === 0 || focused ? null : (
                <span data-slot="tile-news" className="font-semibold text-foreground">
                  {came} new
                </span>
              )}
              {zonesBeside && chipped.hand ? null : zone('hand')}
              {poison?.level === 'danger' ? null : harmful}
              <PlayerEffectChips
                owner={name}
                player={player}
                density="tile"
                pickable={defender.state !== undefined}
              />
              {low || libraryBeside || (zonesBeside && chipped.library) ? null : zone('library')}
              <RevealedFigure player={player} />
              {zones.includes('graveyard') ? zone('graveyard') : null}
              <LiveManaPool
                pool={player.mana}
                className="shrink-0 flex-nowrap text-xs"
                lead="hidden @min-[13rem]/tile:inline"
              />
              <SeatMana
                seat={seat}
                className="shrink-0"
                plain
                bare={deaths > 1 || (deaths === 1 && 'narrow')}
              />
              {zones.filter((one) => !['hand', 'library', 'graveyard'].includes(one)).map(zone)}
              <PlayerCounterChips owner={name} player={player} density="tile" harmful={false} />
              {/* The clocks sit with the figures, so the name row keeps its room for the name and the life. */}
              <BankMark seat={seat} plain />
              <TurnTimeMark seat={seat} />
              <DamageChips chips={chips.damage.filter((chip) => !threats.includes(chip))} density="tile" />
              <TaxChips chips={chips.tax} density="tile" />
              <EnchantChips chips={enchants} density="tile" />
            </>
          )}
        </span>
        {more === 0 ? null : (
          <span
            aria-hidden="true"
            data-slot="tile-more"
            className="absolute inset-y-0 right-0 flex min-w-7 items-center justify-end font-semibold text-foreground tabular-nums"
          >
            +{more}
          </span>
        )}
      </span>
    </button>
  )
})
