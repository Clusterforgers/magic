import { useSeatAnchor } from '@/features/learn/seatAnchors'
import { ChevronDown, Crosshair, GhostIcon } from 'lucide-react'
import { memo, useContext, useState } from 'react'
import { BossBarContext } from './campaign/useBossAbilities'
import type { MouseEvent } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { describeLoss } from '@/features/game/outcome'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId, PlayerId } from '@/protocol/generated'
import { DamageChips, TaxChips, useCommanderChips } from './CommanderChips'
import { cornerSlots, planPod } from './cornerFit'
import { useEnchantChips } from './enchantChips'
import { EnchantChips } from './EnchantChips'
import { defenderOutline, useDefender } from './combat/defender'
import { AttackBadges } from './combat/AttackBadges'
import { ATTACKED_EDGE, useAttacked } from './combat/attacked'
import { LifeForecast } from './combat/LifeForecast'
import { WalkerForecast } from './combat/WalkerForecast'
import { SeatForecast } from './fx/ForecastBadge'
import { LifeFx } from './fx/LifeFx'
import { LiveManaPool } from './LiveManaPool'
import { UntappedSources } from './UntappedSources'
import { usePodRoom } from './podRoom'
import { useSeatNamer } from './names'
import { BankMark } from './BankMark'
import { CrownMarks } from './CrownMarks'
import { CommanderPortrait } from './CommanderPortrait'
import { LandSummary } from './LandSummary'
import { ZoomButton } from './boardZoom'
import {
  NAME_PLATE,
  TURN_PLATE,
  AwayMark,
  CountChip,
  PriorityDot,
  SEAT_EDGE,
  SEAT_LIFE,
  SeatDot,
  seatHueStyle,
  YOUR_TURN_EDGE,
} from './PodParts'
import type { TurnOf } from './PodParts'
import type { ZoneKey } from './podFigures'
import { podCounts, podState, podStateWords, priorityName, showsPriorityDot } from './podFigures'
import {
  commandCardsOf,
  exileOf,
  holdsPriority,
  isActiveSeat,
  isYourTurn,
  NO_IDS,
  playerOf,
  shownHandOf,
} from './selectors'
import { describeMulligan } from './turnText'
import { useCoarsePointer } from './useCoarsePointer'
import { SeatCorner } from './SeatCorner'
import { LibraryTopChip } from './LibraryTopChip'
import { RevealedChip } from './RevealedChip'
import { RingChip } from './RingChip'
import { SpeedChip } from './SpeedChip'
import { PlayerCounterChips } from './PlayerCounterChips'
import { BlessingMark, PlayerEffectChips } from './PlayerEffectChips'
import { CompanionChip } from './CompanionChip'
import { LibraryChip } from './DeckListDialog'
import { StickerSheetsChip } from './StickerSheetsChip'
import { ZoneButton, ZoneFigure } from './ZoneButton'
import { PodList, PodRow } from './PodRow'
import { TurnTimeMark } from './TurnTimeMark'
import { TeamBadge } from '@/components/TeamBadge'
import { memberNames } from '@/lib/teams'
import { useSeatTeam } from './teamLife'
import type { SeatTeam } from './teamLife'
import { BossChip, BossTrack, SpiritMark } from './campaign/CampaignMarks'
import { WaitingMark } from './WaitingMark'
import { SeatOut, isOut } from './SeatOut'

interface SeatPanelProps {
  seat: PlayerId
  /** `panel` is the pod for a column 168 px wide; `line` is rows as wide as a board, for a column of boards or a narrow window. */
  variant?: 'panel' | 'line'
  /** A line keeps all its figures in one row under the name (a crowded grid of opponents, a phone). */
  oneRow?: boolean
  /** A `oneRow` line keeps to its name row, a toggle beside the life showing its figures (a short phone's boss). */
  fold?: boolean
}

/** The floating mana of a pod: one line in a tinted pill, so it reads apart from the untapped sources beside it. */
const POOL_PILL = 'h-5 flex-nowrap gap-x-1.5 rounded-full bg-primary/15 px-1.5 text-xs ring-1 ring-primary/30'

/** The height of a row of chips: 2 px around a chip for its ring, more under a finger (`POD_ROW.line`). */
const POD_LINE_H = 'h-7 pointer-coarse:h-9'

/** A phone's window lower than 640 px has a lower pod (`PHONE_SHORT_POD_PX`): rows of 28 px, pressed up to 12 px above. */
const SHORT_PHONE =
  'max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:gap-0 max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[--hit-shift:4px] max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[&>[data-slot=pod-head]]:h-7 max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[&>[data-slot=pod-head]]:[--hit-shift:-12px] max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[&>[data-slot=pod-figures]]:h-7'

/** The height of a line pod's row of zones, whose chips carry a 28 px picture of the top card. */
const POD_ZONES_H = 'h-9'

/** A click on a pod that no control inside it took picks the seat as the defender. */
function pickOnClick(pick: () => void): (event: MouseEvent<HTMLElement>) => void {
  return (event) => {
    if (event.target instanceof Element && event.target.closest('button, a, [role="button"]') !== null) return
    pick()
  }
}

interface LifeProps {
  seat: PlayerId
  life: number
  as: 'p' | 'span'
  className: string
  /** The seat's team in Two-Headed Giant, whose life total its teammates share. */
  team?: SeatTeam | null
  /** The seat is a fallen hero's Spirit: the figure is drawn in the Spirit's colour beside a ghost. */
  spirit?: boolean
}

/**
 * The life total, the largest figure of a pod; red at 5 or less. In Two-Headed Giant the team's first pod shows the
 * shared total large and the teammate's pod shows it small, marked "shared". A seat out of the game has no life to show.
 */
function Life({ seat, life, as, className, team, spirit = false }: LifeProps) {
  const shared = team != null && team.life !== 'own'
  const small = team?.life === 'teammate'
  const out = usePlay((state) => isOut(state, seat))
  if (out) return <SeatOut as={as} seat={seat} className={className} />
  return (
    <LifeFx
      as={as}
      seat={seat}
      className={cn(
        'shrink-0 font-display leading-none',
        small
          ? 'flex items-baseline gap-1 text-lg font-semibold text-muted-foreground tabular-nums'
          : className,
      )}
    >
      <span className="sr-only" data-shared-life={shared ? team.life : undefined}>
        {shared ? `Team life, shared with ${memberNames(team.mates)}: ` : 'Life '}
      </span>
      {small ? (
        <span aria-hidden="true" className="text-xs font-medium">
          shared
        </span>
      ) : null}
      {spirit ? (
        <GhostIcon aria-hidden="true" data-slot="spirit-life" className="mr-1 inline size-5 text-spirit" />
      ) : null}
      <span
        style={seatHueStyle(seat)}
        className={cn(spirit ? 'text-spirit' : life <= 5 ? 'text-destructive' : SEAT_LIFE)}
      >
        {life}
      </span>
    </LifeFx>
  )
}

/**
 * The pod of a seat: its name with the seat's dot, life as the largest figure, the mana floating in the pool, chips
 * with the number of cards in the hand, library, graveyard and exile, and the commander once the command zone holds
 * one. A slot with nothing to say draws nothing. The root carries `data-seat` for the decision layer and `data-state`,
 * a list of `active` and `priority`. The active seat has its name on a plate of the turn's
 * colour, your pod the your-turn glow with it, and a seat that holds priority without the turn has a dot beside its name. As a `panel` it fits a column 168 px wide: the
 * name, the life, the mana and the zones' pictures, laid out by the column's height (`planPod`); as a `line` it is three
 * rows (the name with the life, the zones, the mana), two in a crowded grid. Every row is one line of a fixed height, so
 * no figure that changes resizes the pod.
 */
export const SeatPanel = memo(function SeatPanel({
  seat,
  variant = 'panel',
  oneRow = false,
  fold = false,
}: SeatPanelProps) {
  const owner = useSeatNamer()(seat)
  const [unfolded, setUnfolded] = useState(false)
  const folded = fold && oneRow && !unfolded
  const player = usePlay((state) => playerOf(state, seat))
  const coach = useSeatAnchor(seat, 'pod')
  const graveyardCoach = useSeatAnchor(seat, 'graveyard')
  const manaCoach = useSeatAnchor(seat, 'mana')
  const exile = usePlay(useShallow((state) => exileOf(state, seat)))
  const commanders = usePlay(useShallow((state) => commandCardsOf(state, seat)))
  const flags = usePlay(
    useShallow((state) => ({
      you: state.seat === seat,
      active: isActiveSeat(state, seat),
      // The viewer's own turn: the pod joins the banner in the "your turn" glow.
      cue: state.seat === seat && isYourTurn(state),
      priority: holdsPriority(state, seat),
      mulligan: state.view?.stage === 'Mulligan',
    })),
  )
  const chips = useCommanderChips(seat)
  const enchants = useEnchantChips(seat)
  const defender = useDefender(seat)
  const attacked = useAttacked(seat)
  const team = useSeatTeam(seat)
  const commanderGame = usePlay((state) => state.view?.format.toLowerCase() === 'commander')
  const room = usePodRoom()
  const coarse = useCoarsePointer()
  // Over a boss's side the abilities bar carries the phase track, so the boss's pod leaves it out.
  const barred = useContext(BossBarContext)
  if (player === undefined) return null
  const graveyard = player.graveyard.cards ?? NO_IDS
  // Your own commanders wait at the end of the hand dock, where they are cast; the pod keeps their chips.
  const drawn = flags.you ? NO_IDS : commanders
  const taxOnCards = chips.tax.filter((chip) => drawn.includes(chip.key))
  const taxLoose = chips.tax.filter((chip) => !drawn.includes(chip.key))
  const counts = podCounts(player, exile.length)
  const theirHand = shownHandOf(player, flags.you)
  // A Delves hero's earned cards: public, listed by a chip beside the command zone; yours are cast from the hand dock too.
  const satchel =
    (player.satchel?.length ?? 0) > 0 ? (
      <ZoneButton
        zone="satchel"
        owner={owner}
        ids={player.satchel ?? NO_IDS}
        marks={player.boss?.satchel}
        density="line"
        thumbs={variant === 'line' && !oneRow}
      />
    ) : null
  const eliminated = player.lost !== null
  // A seat whose client is gone; one that left the game for good is eliminated instead.
  const away = !eliminated && !player.connected
  const marks = {
    ...coach,
    'aria-label': [
      flags.you ? `${owner} (you)` : owner,
      player.boss ? ', boss' : '',
      player.spirit ? ', Spirit' : '',
    ].join(''),
    'data-boss': player.boss ? true : undefined,
    'data-spirit': player.spirit ? true : undefined,
    'data-seat': seat,
    // The card preview covers a pod only after the card it shows (`keepClear.ts`).
    'data-keep-clear': 'pod',
    'data-you': flags.you || undefined,
    'data-active': flags.active || undefined,
    'data-your-turn': flags.cue || undefined,
    'data-eliminated': eliminated || undefined,
    'data-away': away || undefined,
    'data-team': team?.team,
    'data-state': podState(flags.active, flags.priority),
    'data-defender': defender.state,
    'data-attacked': attacked || undefined,
    onClick: defender.state === undefined ? undefined : pickOnClick(defender.pick),
  }
  const words = [
    podStateWords(flags.active, flags.priority),
    defender.state === 'chosen' ? 'Your attackers go here.' : '',
  ]
    .filter((part) => part !== '')
    .join(' ')
  const turn: TurnOf = flags.cue ? 'you' : flags.active ? 'them' : null
  // The glow carries its own ring and edge, so it stands in for the ring classes instead of adding to them.
  const ring = cn(flags.cue ? YOUR_TURN_EDGE : 'ring-1 ring-foreground/10', attacked && ATTACKED_EDGE)
  const line = variant === 'line'
  const mana = <LiveManaPool pool={player.mana} className={POOL_PILL} />
  const notes = (
    <>
      {player.boss && !barred ? <BossTrack boss={player.boss} /> : null}
      {player.lost === null ? null : (
        <p className="rounded-md bg-destructive/10 px-2 py-1 text-xs font-medium text-destructive">
          Eliminated: {describeLoss(player.lost)}
        </p>
      )}
      {flags.mulligan ? (
        <p data-slot="mulligan" className="rounded-md bg-muted px-2 py-1 text-xs">
          Mulligan: {describeMulligan(player.mulligan, player.mulligans)}
        </p>
      ) : null}
    </>
  )
  const timers = (
    <>
      <BankMark seat={seat} />
      <TurnTimeMark seat={seat} />
    </>
  )
  const badged = team?.badge === true
  // The name line is one row in every pod: a name too long for it is cut short, its title the whole name.
  const name = (
    <div data-slot="pod-name" className="flex min-w-0 flex-nowrap items-center gap-x-1.5">
      <span data-slot="name-plate" className={cn(NAME_PLATE, turn !== null && TURN_PLATE[turn])}>
        <SeatDot seat={seat} className={turn === null ? undefined : 'ring-1 ring-current'} />
        <h3 title={owner} className="truncate font-display text-sm leading-5 font-semibold">
          {owner}
        </h3>
      </span>
      {/* A pod column's name row keeps one line, as in a duel: its badge is the dot and the number. */}
      {team === null || !team.badge ? null : <TeamBadge team={team.team} size={line ? 'chip' : 'mini'} />}
      {player.boss ? <BossChip compact={!line} /> : null}
      {player.spirit ? <SpiritMark compact={line} /> : null}
      {defender.state === 'chosen' ? (
        <Crosshair aria-hidden="true" className="size-3.5 shrink-0 text-primary" />
      ) : null}
      {/* A panel under attack gives the mark's room to the name: the pod at your own board needs no word for it. */}
      {flags.you ? (
        <span
          data-slot="you-mark"
          className={cn(
            'shrink-0 text-xs text-muted-foreground',
            line && '@max-sm:hidden',
            !line && attacked && 'sr-only',
          )}
        >
          you
        </span>
      ) : null}
      {showsPriorityDot(flags.active, flags.priority) ? (
        <PriorityDot label={priorityName(owner, flags.you)} />
      ) : null}
      {/* A panel's name shares its row with the attacks at the seat, so its crowns stand at the row's end with them. */}
      {line ? <CrownMarks seat={seat} owner={owner} /> : null}
      {badged ? null : <BlessingMark player={player} owner={owner} />}
      {away ? <AwayMark /> : null}
      <WaitingMark seat={seat} />
      {line ? <ZoomButton seat={seat} owner={owner} /> : null}
    </div>
  )

  if (line) {
    // The words of what marks the seat come before the small pictures of its zones.
    const marksCount =
      chips.tax.length +
      chips.damage.length +
      enchants.length +
      (player.effects?.length ?? 0) +
      Number(player.dungeon !== undefined)
    const thumbs = oneRow ? false : marksCount > 2 ? 'wide' : true
    const hand =
      theirHand === null ? (
        <CountChip zone="hand" count={counts.hand} density="line" />
      ) : (
        <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" />
      )
    const library = <LibraryChip seat={seat} owner={owner} count={counts.library} density="line" />
    const grave = (
      <ZoneButton
        zone="graveyard"
        owner={owner}
        ids={graveyard}
        density="line"
        thumbs={thumbs}
        coach={graveyardCoach}
      />
    )
    // The cards a seat owns outside the game's piles, each chip opening its list.
    const zones = (
      <>
        <ZoneButton zone="exile" owner={owner} ids={exile} density="line" thumbs={thumbs} />
        {commanders.length > 0 ? (
          <ZoneButton zone="command" owner={owner} ids={commanders} density="line" thumbs={thumbs} />
        ) : null}
        {satchel}
      </>
    )
    const marksOfSeat = (
      <>
        <TaxChips chips={chips.tax} density="line" brief />
        <DamageChips chips={chips.damage} density="line" brief />
        <PlayerCounterChips owner={owner} player={player} density="line" />
        <EnchantChips chips={enchants} density="line" />
        {badged ? <BlessingMark player={player} owner={owner} /> : null}
        <PlayerEffectChips owner={owner} player={player} density="line" />
        {notes}
      </>
    )
    const rest = (
      <>
        <LibraryTopChip player={player} {...(flags.you ? {} : { owner })} thumb={16} />
        <RevealedChip owner={owner} player={player} density="line" />
        <RingChip owner={owner} player={player} density="line" />
        <SpeedChip owner={owner} player={player} density="line" />
        <CompanionChip owner={owner} player={player} />
        <StickerSheetsChip player={player} />
        {counts.attractions > 0 ? (
          <CountChip zone="attractions" count={counts.attractions} density="line" />
        ) : null}
        {counts.contraptions > 0 ? (
          <CountChip zone="contraptions" count={counts.contraptions} density="line" />
        ) : null}
      </>
    )
    const lands = <LandSummary seat={seat} owner={owner} density="line" />
    const pool = <LiveManaPool pool={player.mana} className={POOL_PILL} />
    return (
      <section
        {...marks}
        data-variant="line"
        style={seatHueStyle(seat)}
        className={cn(
          '@container relative plaque flex min-w-0 flex-col rounded-xl px-2 text-card-foreground',
          oneRow ? 'gap-1 py-0.5' : 'gap-0.5 py-1',
          // The chips of the first row are pressed from above it, those of the last from below, so no two areas meet.
          oneRow &&
            'pointer-coarse:[--hit-shift:-3px] pointer-coarse:[&>[data-slot=pod-head]]:h-8 pointer-coarse:[&>[data-slot=pod-head]]:[--hit-shift:-6px]',
          oneRow && SHORT_PHONE,
          ring,
          eliminated && 'border-l-4 border-destructive',
          player.boss ? 'border-2 border-boss' : SEAT_EDGE,
          defenderOutline(defender.state),
          defender.state === 'chosen' && 'bg-primary/10',
        )}
      >
        {/* The name row never wraps: the name is cut short before the figures beside the life give way. */}
        <div
          data-slot="pod-head"
          className={cn('flex min-w-0 shrink-0 items-center justify-between gap-2', oneRow ? 'h-6' : 'h-8')}
        >
          <div className="flex min-w-0 items-center gap-2">
            <CommanderPortrait ids={commanders} className={oneRow ? 'size-6' : 'size-8'} />
            {name}
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            {/* Beside the life, in view while the rows under it scroll: the hand with the graveyard of a two-line pod,
                with the library of a roomy one, whose zones have a row of their own. */}
            <div
              role="group"
              aria-label={oneRow ? `${owner}'s hand and graveyard` : `${owner}'s hand and library`}
              data-slot="pod-key"
              className="flex items-center gap-1"
            >
              {hand}
              {oneRow ? grave : library}
              {/* A team's badge needs the room of the clock and the blessing: they go to the rows under the name. The
                  clock does too in a two-line pod, whose name would be cut to a letter. */}
              {badged || oneRow ? null : timers}
            </div>
            <AttackBadges seat={seat} />
            <SeatForecast seat={seat} />
            <WalkerForecast seat={seat} />
            <LifeForecast seat={seat} />
            <Life
              seat={seat}
              life={player.life}
              as="span"
              // Two lines of a crowded grid's pod are as high as its figures' row: the life keeps its size on a 24 px line.
              className={cn('font-semibold tabular-nums', oneRow ? 'text-2xl leading-6' : 'text-3xl')}
              team={team}
              spirit={player.spirit === true}
            />
            {fold && oneRow ? (
              <button
                type="button"
                data-slot="pod-fold"
                aria-expanded={!folded}
                aria-label={folded ? `Show ${owner}'s zones` : `Hide ${owner}'s zones`}
                title={folded ? `Show ${owner}'s zones` : `Hide ${owner}'s zones`}
                onClick={() => setUnfolded((was) => !was)}
                // The hit area reaches past the 16 px chevron, a thumb's width.
                className="-my-1 -mr-1 grid size-8 shrink-0 place-items-center rounded-md text-muted-foreground outline-none hover:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-primary"
              >
                <ChevronDown
                  aria-hidden="true"
                  className={cn(
                    'size-4 transition-transform motion-reduce:transition-none',
                    !folded && 'rotate-180',
                  )}
                />
              </button>
            ) : null}
          </div>
        </div>
        {oneRow ? (
          // One row of figures: a crowded grid keeps every pod two lines high, so the boards under them keep their room.
          <PodRow slot="pod-figures" owner={owner} className={folded ? 'hidden' : POD_LINE_H}>
            {/* The lands lead the row: their chip and what they leave untapped stay in view however many figures follow
                (a phone, whose lands show it, keeps the chip). */}
            {lands}
            <UntappedSources seat={seat} dense className="flex-nowrap @min-[21rem]:gap-x-1 max-sm:hidden" />
            {timers}
            <div role="group" aria-label={`${owner}'s zones`} className="contents">
              {library}
              {zones}
            </div>
            <div data-slot="pod-status" className="contents">
              {pool}
              {marksOfSeat}
            </div>
            {rest}
          </PodRow>
        ) : (
          <>
            {/* A roomy pod has two rows under the name, each one line whatever it holds: the zones with what marks
                the seat, then its mana. Tapping a land or floating mana changes a figure and moves no row. */}
            <PodRow slot="pod-zones" owner={owner} className={POD_ZONES_H}>
              <div role="group" aria-label={`${owner}'s zones`} className="contents">
                {grave}
                {zones}
              </div>
              <div data-slot="pod-status" className="contents">
                {marksOfSeat}
              </div>
            </PodRow>
            <PodRow slot="pod-mana" owner={owner} className={POD_LINE_H}>
              {lands}
              {/* A phone keeps the pod to its figures: the lands under it show what is untapped. */}
              <UntappedSources seat={seat} dense className="flex-nowrap @min-[21rem]:gap-x-1 max-sm:hidden" />
              {pool}
              {rest}
              {badged ? timers : null}
            </PodRow>
          </>
        )}
        {words === '' ? null : <p className="sr-only">{words}</p>}
      </section>
    )
  }

  // The rows of a panel and its pictures follow from the column's height alone (`planPod`): nothing the pod shows
  // resizes or moves them.
  const commandSlot = commanderGame && (player.commanders?.length ?? 0) > 0
  const { tier, corner, chipsRow } = planPod({
    // A boss's pod has a border all round: 2 px more than a seat's top edge.
    height: room.height === null || !player.boss ? room.height : room.height - 2,
    coarse,
    note: (player.boss != null && !barred) || player.lost !== null || flags.mulligan,
    ...cornerSlots(commanders.length, flags.you, commandSlot),
  })
  const roomy = tier === 'roomy'
  // Beside the life the hand and library are quiet figures without a chip's background.
  const handChips = (
    <>
      {theirHand === null ? (
        <CountChip zone="hand" count={counts.hand} density="tile" />
      ) : (
        <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" className="h-5" />
      )}
      <LibraryChip seat={seat} owner={owner} count={counts.library} density="tile" />
    </>
  )
  const extraChips = (
    <>
      <LandSummary seat={seat} owner={owner} density="line" short />
      <LibraryTopChip player={player} {...(flags.you ? {} : { owner })} thumb={16} />
      {satchel}
      {/* One damage chip is the figure alone; with several each keeps the name of its commander. */}
      <DamageChips chips={chips.damage} density="line" compact={chips.damage.length === 1} />
      {/* What keeps the seat from acting stands before its counts, so a short row still shows it. */}
      <PlayerEffectChips owner={owner} player={player} density="line" />
      {badged ? <BlessingMark player={player} owner={owner} /> : null}
      <TaxChips chips={taxLoose} density="line" compact />
      <PlayerCounterChips owner={owner} player={player} density="line" />
      <RevealedChip owner={owner} player={player} density="line" />
      <RingChip owner={owner} player={player} density="line" />
      <SpeedChip owner={owner} player={player} density="line" />
      <CompanionChip owner={owner} player={player} />
      <StickerSheetsChip player={player} />
      {counts.attractions > 0 ? (
        <CountChip zone="attractions" count={counts.attractions} density="line" />
      ) : null}
      {counts.contraptions > 0 ? (
        <CountChip zone="contraptions" count={counts.contraptions} density="line" />
      ) : null}
      <EnchantChips chips={enchants} density="line" />
    </>
  )
  const sources = <UntappedSources seat={seat} dense className="flex-nowrap" />
  const loss = (
    <>
      <SeatForecast seat={seat} />
      <LifeForecast seat={seat} />
    </>
  )
  const shell = cn(
    '@container relative flex min-w-0 flex-col plaque rounded-xl text-card-foreground',
    ring,
    eliminated && 'border-l-4 border-destructive',
    player.boss ? 'border-2 border-boss' : SEAT_EDGE,
    defenderOutline(defender.state),
    defender.state === 'chosen' && 'bg-primary/10',
  )
  if (tier === 'slim') {
    const zones: readonly [ZoneKey, readonly ObjectId[], number][] = [
      ['hand', NO_IDS, counts.hand],
      ['library', NO_IDS, counts.library],
      ['graveyard', graveyard, counts.graveyard],
      ['exile', exile, counts.exile],
      ['command', drawn, drawn.length],
    ]
    const piles = (
      <>
        {theirHand === null ? (
          <CountChip zone="hand" count={counts.hand} density="line" />
        ) : (
          <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" />
        )}
        <LibraryChip seat={seat} owner={owner} count={counts.library} density="line" />
        <ZoneButton zone="graveyard" owner={owner} ids={graveyard} density="line" />
        <ZoneButton zone="exile" owner={owner} ids={exile} density="line" />
        {commanders.length > 0 ? (
          <ZoneButton zone="command" owner={owner} ids={commanders} density="line" />
        ) : null}
      </>
    )
    return (
      <section
        {...marks}
        data-variant="panel"
        data-tier={tier}
        style={seatHueStyle(seat)}
        className={cn(shell, 'gap-0.5 p-1 px-2')}
      >
        <div
          data-slot="pod-name-row"
          className="flex h-6 min-w-0 shrink-0 items-center justify-between gap-1.5 [&_[data-slot=you-mark]]:sr-only"
        >
          <div className="flex min-w-0 flex-1">{name}</div>
          <span className="flex shrink-0 items-center gap-1">
            <AttackBadges seat={seat} />
            <WalkerForecast seat={seat} short />
            {loss}
            <CrownMarks seat={seat} owner={owner} />
            <Life
              seat={seat}
              life={player.life}
              as="p"
              className="text-2xl leading-6 font-semibold tabular-nums"
              team={team}
              spirit={player.spirit === true}
            />
          </span>
        </div>
        {/* One press area as wide as the pod: five of a finger's width would not stand side by side in it. */}
        <PodList
          slot="pod-zones"
          owner={owner}
          label={`${owner}'s zones and marks, opens the list`}
          title={`Everything about ${owner}`}
          className="relative -mx-0.5 flex h-7 shrink-0 items-center justify-between rounded-lg border border-border-strong/60 px-1.5 text-muted-foreground pointer-coarse:h-9"
          list={
            <>
              {piles}
              {timers}
              {mana}
              {sources}
              {taxOnCards.length === 0 ? null : <TaxChips chips={taxOnCards} density="line" compact />}
              {extraChips}
            </>
          }
        >
          {zones.map(([zone, ids, count]) =>
            zone === 'command' && count === 0 ? null : (
              <ZoneFigure
                key={zone}
                zone={zone}
                ids={ids}
                count={count}
                coach={zone === 'graveyard' ? graveyardCoach : undefined}
              />
            ),
          )}
        </PodList>
        {chipsRow ? (
          <PodRow coach={manaCoach} slot="pod-more" owner={owner} className={POD_LINE_H}>
            {mana}
            {sources}
            {extraChips}
          </PodRow>
        ) : null}
        {words === '' ? null : <p className="sr-only">{words}</p>}
        <div data-slot="pod-status" className="grid shrink-0 content-start gap-1 empty:hidden">
          {notes}
        </div>
      </section>
    )
  }
  return (
    <section
      {...marks}
      data-variant="panel"
      data-tier={tier}
      style={seatHueStyle(seat)}
      className={cn(
        shell,
        'p-2',
        // A cramped pod's rows stand closer, so it fits the least column the split leaves (`POD_CRAMPED_PX`); a snug
        // pod's too, so the mana's two lines come 6 px sooner (`POD_SNUG_PX`).
        tier === 'cramped' || tier === 'snug' ? 'gap-1.5' : 'gap-2',
      )}
    >
      {/* Every row above the corner has one height and one line: a figure that changes never moves a row or a picture. */}
      <div
        data-slot="pod-name-row"
        className="flex h-6 min-w-0 shrink-0 items-center justify-between gap-1.5"
      >
        <div className="flex min-w-0 flex-1">{name}</div>
        {/* The attacks at the seat and what they would do stand at the end of its name row; the name gives way to them. */}
        <span className="flex shrink-0 items-center gap-1 empty:hidden">
          <AttackBadges seat={seat} />
          <WalkerForecast seat={seat} short />
          <CrownMarks seat={seat} owner={owner} />
        </span>
      </div>
      <div data-slot="pod-life-row" className="flex h-10 min-w-0 shrink-0 items-center justify-between gap-2">
        <div className="flex min-w-0 shrink-0 items-center gap-1.5">
          <Life
            seat={seat}
            life={player.life}
            as="p"
            className="text-life"
            team={team}
            spirit={player.spirit === true}
          />
          {loss}
        </div>
        {/* Two lines of quiet figures at the life's right: the hand and library over the clocks. */}
        <div
          data-slot="pod-meta"
          className="grid min-w-0 grid-rows-[1.25rem_1.25rem] justify-items-end overflow-hidden"
        >
          <span className="flex min-w-0 items-center gap-2">{handChips}</span>
          <span className="flex min-w-0 items-center gap-1.5">{timers}</span>
        </div>
      </div>
      {words === '' ? null : <p className="sr-only">{words}</p>}
      {/* A note (a mulligan, a loss, a boss's phases) is whole words on lines of its own; the plan keeps its room. */}
      <div data-slot="pod-status" className="grid shrink-0 content-start gap-1 empty:hidden">
        {notes}
      </div>
      {roomy || tier === 'snug' ? (
        // The mana block: what the seat could still make over what floats, each on a line of its own that is always
        // there, so tapping a land moves nothing and neither figure scrolls out of view. A snug pod's chips follow
        // what floats on its line.
        <div {...manaCoach} data-slot="pod-mana" className="grid shrink-0 grid-cols-[minmax(0,1fr)]">
          <PodRow slot="mana-sources-row" owner={owner} className="h-5">
            {sources}
          </PodRow>
          <PodRow slot="mana-slot" owner={owner} className={chipsRow ? 'h-6' : POD_LINE_H}>
            {mana}
            {chipsRow ? null : extraChips}
          </PodRow>
        </div>
      ) : (
        // One row for the mana, what floats first; the pod's chips follow in it.
        <PodRow coach={manaCoach} slot="pod-more" owner={owner} className={POD_LINE_H}>
          {mana}
          {sources}
          {extraChips}
        </PodRow>
      )}
      <SeatCorner
        owner={owner}
        graveyardCoach={graveyardCoach}
        graveyard={graveyard}
        exile={exile}
        commanders={commanders}
        inDock={flags.you}
        commandSlot={commandSlot}
        tax={taxOnCards}
        plan={corner}
      />
      {/* The chips under the pictures: the first of them lengthens the pod at its foot and moves nothing above it. */}
      {chipsRow ? (
        <PodRow slot="pod-counts" owner={owner} className={POD_LINE_H} folds>
          {extraChips}
        </PodRow>
      ) : null}
    </section>
  )
})
