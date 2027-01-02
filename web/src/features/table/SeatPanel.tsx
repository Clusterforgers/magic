import { useSeatAnchor } from '@/features/learn/seatAnchors'
import { ChevronDown, Crosshair, GhostIcon } from 'lucide-react'
import { memo, useContext, useState } from 'react'
import { BossBarContext } from './campaign/useBossAbilities'
import type { MouseEvent } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { describeLoss, lossNote } from '@/features/game/outcome'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ManaPool, ObjectId, PlayerId } from '@/protocol/generated'
import { DamageChips, TaxChips, nearLethal, useCommanderChips } from './CommanderChips'
import { planPod } from './cornerFit'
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
import { SeatMana } from './SeatMana'
import { usePodRoom } from './podRoom'
import { useSeatNamer, useVoicedNamer } from './names'
import { speak } from './speech'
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
  signRoom,
  SEAT_EDGE,
  SEAT_LIFE,
  SeatDot,
  seatHueStyle,
  YOUR_TURN_EDGE,
} from './PodParts'
import type { TurnOf } from './PodParts'
import type { ZoneKey } from './podFigures'
import { lifeFigure, podCounts, podState, podStateWords, priorityName, showsPriorityDot } from './podFigures'
import {
  commandCardsOf,
  exileOf,
  holdsPriority,
  isActiveSeat,
  isYourTurn,
  NO_IDS,
  shownHandOf,
} from './selectors'
import { describeMulligan } from './turnText'
import { useCoarsePointer, useShortPhone } from './useCoarsePointer'
import { SeatCommander } from './SeatCommander'
import { PileUses, SeatPiles } from './SeatPiles'
import { LibraryTopChip } from './LibraryTopChip'
import { RevealedChip } from './RevealedChip'
import { RingChip } from './RingChip'
import { SpeedChip } from './SpeedChip'
import { PlayerCounterChips } from './PlayerCounterChips'
import { BlessingMark, PlayerEffectChips } from './PlayerEffectChips'
import { CompanionChip } from './CompanionChip'
import { LibraryChip } from './DeckListDialog'
import { hasMore, listOf } from './deckLists'
import { StickerSheetsChip } from './StickerSheetsChip'
import { ZoneButton, ZoneFigure } from './ZoneButton'
import { PodList, PodRow } from './PodRow'
import { TurnTimeMark } from './TurnTimeMark'
import { TeamBadge } from '@/components/TeamBadge'
import { memberNames } from '@/lib/teams'
import { useSeatTeam } from './teamLife'
import type { SeatTeam } from './teamLife'
import { BossChip, BossTrack, SpiritMark } from './campaign/CampaignMarks'
import { useWaitedOn, WaitingMark } from './WaitingMark'
import { useWatchable } from './watching/useWatching'
import { WatchFromButton } from './watching/WatchFromButton'
import { usePlayer } from './usePlayer'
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

/** The pool on a line of its own in a pod column: six kinds of mana stand in it. */
const POOL_COLUMN =
  'h-5 flex-nowrap gap-x-0.5 rounded-full bg-primary/15 px-1 text-xs ring-1 ring-primary/30 [&_[data-words]]:hidden [&_[data-mana]]:gap-px [&_[data-mana]>:first-child]:size-3.5'

/** A pool too wide for that line: its kinds stand loose, those that do not fit in the count of the line. */
const POOL_LOOSE =
  'contents text-xs [&_[data-words]]:hidden [&_[data-mana]]:h-5 [&_[data-mana]]:gap-px [&_[data-mana]]:rounded-full [&_[data-mana]]:bg-primary/15 [&_[data-mana]]:px-0.5 [&_[data-mana]>:first-child]:size-3.5'

/** Whether the pool of a column stands in one pill: a symbol takes 17 px, a digit 7, a mark (a lock, a rider) 14. */
function poolFits(pool: ManaPool): boolean {
  const counts = pool.counts.filter((count) => count > 0)
  const extra = (pool.restricted?.length ?? 0) * 40
  return counts.reduce((sum, count) => sum + 17 + 7 * String(count).length, extra) <= 142
}

/** From this many letters a name takes two lines of a pod column. */
const LONG_NAME = 11

/** The height of a row of chips: 2 px around a chip for its ring, more under a finger (`POD_ROW.line`). */
const POD_LINE_H = 'h-7 pointer-coarse:h-9'

/**
 * A phone's window lower than 640 px has a lower pod (`PHONE_SHORT_POD_PX`): rows of 28 px. The cards of the hand stand
 * close under it, so its chips are pressed from above, where the name row then holds no button (`useShortPhone`).
 */
const SHORT_PHONE =
  'max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:gap-0 max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[--hit-shift:-8px] max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[&>[data-slot=pod-head]]:h-7 max-sm:[@media(max-height:639px)_and_(pointer:coarse)]:[&>[data-slot=pod-figures]]:h-7'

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
  const figure = lifeFigure(life)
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
          : cn(className, figure.size !== 'full' && (figure.size === 'less' ? 'text-2xl' : 'text-xl')),
      )}
    >
      <span className="sr-only" data-shared-life={shared ? team.life : undefined}>
        {shared ? `Team life, shared with ${memberNames(team.mates)}: ` : 'Life '}
      </span>
      {small ? (
        // Where the name shares a narrow row with the life the word goes first; the smaller figure still says it.
        <span aria-hidden="true" className="text-xs font-medium low:hidden @min-[14rem]:@max-[22rem]:hidden">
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
        {figure.text === String(life) ? (
          life
        ) : (
          <>
            <span aria-hidden="true" title={life.toLocaleString('en-US')}>
              {figure.text}
            </span>
            <span className="sr-only">{life}</span>
          </>
        )}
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
  const fallNames = { seat, name: useVoicedNamer() }
  const [unfolded, setUnfolded] = useState(false)
  const folded = fold && oneRow && !unfolded
  const player = usePlayer(seat)
  const coach = useSeatAnchor(seat, 'pod')
  const graveyardCoach = useSeatAnchor(seat, 'graveyard')
  const manaCoach = useSeatAnchor(seat, 'mana')
  const exile = usePlay(useShallow((state) => exileOf(state, seat)))
  const commanders = usePlay(useShallow((state) => commandCardsOf(state, seat)))
  const flags = usePlay(
    useShallow((state) => ({
      you: state.seat === seat,
      // A spectator sits beside the seat and is not its player.
      yours: state.seat === seat && state.view?.spectator !== true,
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
  const waited = useWaitedOn(seat)
  const team = useSeatTeam(seat)
  const decked = usePlay((state) => hasMore(listOf(state.deckLists, seat)))
  const commanderGame = usePlay((state) => state.view?.format.toLowerCase() === 'commander')
  const room = usePodRoom()
  const watchable = useWatchable(seat)
  const coarse = useCoarsePointer()
  const short = useShortPhone()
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
      flags.yours ? `${owner} (you)` : owner,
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
  const unmarked = !line && attacked
  // The number of all the mana leads what floats, which it holds: beside it on one line it goes without its word.
  const floats = player.mana.counts.some((count) => count > 0)
  const mana = (
    <LiveManaPool
      pool={player.mana}
      className={line ? POOL_PILL : poolFits(player.mana) ? POOL_COLUMN : POOL_LOOSE}
    />
  )
  const notes = (
    <>
      {player.boss && !barred ? <BossTrack boss={player.boss} /> : null}
      {player.lost === null ? null : (
        <p className="rounded-md bg-destructive/10 px-2 py-1 text-xs font-medium text-destructive">
          <span className="sr-only">
            Eliminated: {speak(describeLoss(player.lost, player.fall, fallNames))}
          </span>
          <span aria-hidden="true">{speak(lossNote(player.lost, player.fall, fallNames))}</span>
        </p>
      )}
      {flags.mulligan ? (
        // Another seat's column in a low window has no room for the line, which would be cut through; the strip says it.
        <p
          data-slot="mulligan"
          className={cn(
            'rounded-md bg-muted px-2 py-1 text-xs',
            variant !== 'line' && !flags.you && 'low:sr-only',
          )}
        >
          Mulligan: {describeMulligan(player.mulligan, player.mulligans)}
        </p>
      ) : null}
    </>
  )
  const timers = (
    <>
      {/* Beside the life the count stands without its word where the name or the seat's own clock needs the room. */}
      <BankMark seat={seat} room={line ? (oneRow || team?.badge === true ? 'row' : 'name') : 'none'} />
      <TurnTimeMark seat={seat} />
    </>
  )
  // The commander damage that is close to killing the seat leads its marks.
  const threats = nearLethal(chips.damage)
  const badged = team?.badge === true
  const chip = badged || player.boss !== undefined || player.spirit === true
  const signs = signRoom(owner, away, chip, line && oneRow)
  // Beside the attacks at the seat a long word would break after its first letters: the name keeps one line then.
  const twoLines =
    owner.length > LONG_NAME && !(attacked && owner.split(/\s+/).some((word) => word.length > 9))
  // The name line is one row in every pod: a name too long for it is cut short, its title the whole name.
  const name = (
    <div data-slot="pod-name" className="flex min-w-0 flex-nowrap items-center gap-x-1.5">
      <span
        data-slot="name-plate"
        className={cn(
          NAME_PLATE,
          line ? 'min-w-9' : attacked && 'min-w-12',
          turn !== null && TURN_PLATE[turn],
        )}
      >
        {watchable ? (
          <WatchFromButton seat={seat} owner={owner} plated={turn !== null} />
        ) : (
          <SeatDot seat={seat} className={turn === null ? undefined : 'ring-1 ring-current'} />
        )}
        <h3
          title={owner}
          className={cn(
            'font-semibold',
            // A column writes a long name on two lines of small type; a name too long for them ends between two words.
            !line && twoLines
              ? 'line-clamp-2 text-xs leading-[0.8125rem] break-words'
              : cn(
                  'truncate font-display leading-5',
                  !line && owner.length > LONG_NAME ? 'text-xs' : 'text-sm',
                ),
          )}
        >
          {owner}
        </h3>
      </span>
      {/* Where the name shares its row with the figures (a column, a pod of two lines) the badge is the dot and the number. */}
      {team === null || !team.badge ? null : (
        <TeamBadge
          team={team.team}
          size={line && !oneRow ? 'chip' : 'mini'}
          // On a narrow pod the badge's word gives its room to a name of more than a few letters.
          className={owner.length > 5 ? '@max-md:[&_[data-word]]:sr-only' : undefined}
        />
      )}
      {player.boss ? <BossChip compact={!line} /> : null}
      {player.spirit ? <SpiritMark compact={line} /> : null}
      {defender.state === 'chosen' ? (
        <Crosshair aria-hidden="true" data-slot="aim-mark" className="size-3.5 shrink-0 text-primary" />
      ) : null}
      {/* A column gives the mark's room to the name: the pod at your own board needs no word for it. */}
      {flags.yours ? (
        <span
          data-slot="you-mark"
          className={cn('shrink-0 text-xs text-muted-foreground', line ? '@max-sm:hidden' : 'sr-only')}
        >
          you
        </span>
      ) : null}
      {/* Before the signs that come and go with every pass, so the button never leaves the mouse. */}
      {line ? <ZoomButton seat={seat} owner={owner} /> : null}
      {/* The waiting mark says more than the dot, so a seat wears one of the two. */}
      {showsPriorityDot(flags.active, flags.priority) && !flags.you && (unmarked || waited === null) ? (
        <PriorityDot label={priorityName(owner, flags.yours)} room={signs} />
      ) : null}
      {/* Two lines keep the signs of the crowns in view beside the name; any other pod says them in words among its marks. */}
      {line && oneRow ? <CrownMarks seat={seat} owner={owner} word={false} /> : null}
      {away ? <AwayMark /> : null}
      {/* Beside the attacks at a seat a column has no room for it and the name; the strip says whom the game waits for. */}
      {unmarked ? null : <WaitingMark seat={seat} room={signs} />}
    </div>
  )

  if (line) {
    const hand =
      theirHand === null ? (
        <CountChip zone="hand" count={counts.hand} density="line" />
      ) : (
        <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" />
      )
    const library = <LibraryChip seat={seat} owner={owner} count={counts.library} density="line" />
    const grave = (
      <ZoneButton zone="graveyard" owner={owner} ids={graveyard} density="line" coach={graveyardCoach} />
    )
    // The cards a seat owns outside the game's piles, each chip opening its list.
    const zones = (
      <>
        <ZoneButton zone="exile" owner={owner} ids={exile} density="line" />
        {commanders.length > 0 ? (
          <ZoneButton zone="command" owner={owner} ids={commanders} density="line" thumbs={!oneRow} />
        ) : null}
        {satchel}
      </>
    )
    const marksOfSeat = (
      <>
        {/* In another's one full row the figure stays beside their mana and the commander's name gives way. */}
        <DamageChips chips={threats} density="line" terse={oneRow && !flags.you} />
        <PlayerCounterChips owner={owner} player={player} density="line" harmful />
        <PlayerEffectChips owner={owner} player={player} density="line" terse={oneRow} />
        {oneRow ? null : <CrownMarks seat={seat} owner={owner} word />}
        <PileUses graveyard={graveyard} exile={exile} />
        <DamageChips chips={chips.damage.filter((chip) => !threats.includes(chip))} density="line" />
        <BlessingMark player={player} owner={owner} />
        <EnchantChips chips={enchants} density="line" />
        <PlayerCounterChips owner={owner} player={player} density="line" harmful={false} />
        <TaxChips chips={chips.tax} density="line" brief />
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
    const pool = <LiveManaPool pool={player.mana} className={POOL_PILL} lead="" />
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
            'pointer-coarse:[--hit-shift:-3px] pointer-coarse:[&>[data-slot=pod-head]]:h-8 pointer-coarse:[&>[data-slot=pod-head]]:[--hit-shift:-9px]',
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
              aria-label={
                !oneRow
                  ? `${owner}'s hand and library`
                  : short
                    ? `${owner}'s hand`
                    : `${owner}'s hand and graveyard`
              }
              data-slot="pod-key"
              className="flex items-center gap-1"
            >
              {hand}
              {!oneRow ? library : short ? null : grave}
              {/* A team's badge needs the room of the clock and the blessing: they go to the rows under the name. The
                  clock does too in a two-line pod, whose name would be cut to a letter. */}
              {badged || oneRow ? null : timers}
            </div>
            <AttackBadges seat={seat} />
            <SeatForecast seat={seat} />
            <WalkerForecast seat={seat} />
            <Life
              seat={seat}
              life={player.life}
              as="span"
              // Two lines of a crowded grid's pod are as high as its figures' row: the life keeps its size on a 24 px line.
              className={cn('font-semibold tabular-nums', oneRow ? 'text-2xl leading-6' : 'text-3xl')}
              team={team}
              spirit={player.spirit === true}
            />
            <LifeForecast seat={seat} />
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
            {/* The lands lead the row: their chip and the mana the seat can make stay in view however many figures follow. */}
            {lands}
            <SeatMana seat={seat} bare={flags.you && floats} />
            {timers}
            <div role="group" aria-label={`${owner}'s zones`} className="contents">
              {library}
              {short ? grave : null}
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
              <SeatMana seat={seat} />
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

  const commandSlot = commanderGame && (player.commanders?.length ?? 0) > 0
  // The parts of a panel follow from the column's height alone (`planPod`): nothing the pod shows resizes or moves them.
  const height = room.height
  const plan = planPod({
    // A boss's pod has a border all round: 2 px more than a seat's top edge.
    height: height === null || !player.boss ? height : height - 2,
    coarse,
    note: (player.boss != null && !barred) || player.lost !== null || flags.mulligan,
    commander: !flags.you && commandSlot,
    cards: graveyard.length + exile.length,
  })
  const { tier, chipsRow } = plan
  // A low pod has one line for its mana and its marks, and at most a line of names for its piles.
  const low = tier !== 'slim' && plan.marks === 0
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
  // What the seat has beyond its cards, what it needs to know first at the head: what may kill it and what binds it, then what it holds, then what it counts.
  const extraChips = (
    <>
      {tier === 'slim' ? <LandSummary seat={seat} owner={owner} density="line" short /> : null}
      {/* On the one line of a low pod a commander's name gives way, so every way to lose stands beside the other. */}
      <DamageChips chips={threats} density="line" terse={low} />
      <PlayerCounterChips owner={owner} player={player} density="line" harmful />
      <PlayerEffectChips owner={owner} player={player} density="line" />
      <CrownMarks seat={seat} owner={owner} word />
      <DamageChips chips={chips.damage.filter((chip) => !threats.includes(chip))} density="line" />
      <BlessingMark player={player} owner={owner} />
      <EnchantChips chips={enchants} density="line" />
      <LibraryTopChip player={player} {...(flags.you ? {} : { owner })} thumb={16} />
      <RevealedChip owner={owner} player={player} density="line" />
      {satchel}
      <PlayerCounterChips owner={owner} player={player} density="line" harmful={false} />
      <TaxChips
        chips={tier === 'slim' ? taxLoose : flags.you ? chips.tax : []}
        density="line"
        compact={tier === 'slim'}
        // Two commanders need their names, which leave a column no room for a sentence.
        brief={tier === 'full' && (player.commanders?.length ?? 0) > 1}
      />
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
      {tier === 'full' && plan.manaLines === 1 ? (
        <LandSummary seat={seat} owner={owner} density="line" short />
      ) : null}
    </>
  )
  // Where the mana shares its line with the marks, one figure for all of it stays when the colours have no room.
  const sources = (
    <SeatMana
      seat={seat}

      bare={plan.manaLines === 1 && (threats.length > 0 || floats)}
      zero={plan.manaLines === 2}
    />
  )
  // What a declared attack takes stands beside the life; the words of a stack item are too long for that row.
  const loss = <LifeForecast seat={seat} />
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
    // In a low pod whose deck may be looked through the sign opens the deck list itself, with the zones and marks above.
    const listed = plan.oneRow && decked
    const piles = (
      <>
        {theirHand === null ? (
          <CountChip zone="hand" count={counts.hand} density="line" />
        ) : (
          <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" />
        )}
        {listed ? (
          <CountChip zone="library" count={counts.library} density="line" />
        ) : (
          <LibraryChip seat={seat} owner={owner} count={counts.library} density="line" />
        )}
        <ZoneButton zone="graveyard" owner={owner} ids={graveyard} density="line" />
        <ZoneButton zone="exile" owner={owner} ids={exile} density="line" />
        {commanders.length > 0 ? (
          <ZoneButton zone="command" owner={owner} ids={commanders} density="line" />
        ) : null}
      </>
    )
    const everything = (
      <>
        {piles}
        {timers}
        {mana}
        {sources}
        {taxOnCards.length === 0 ? null : <TaxChips chips={taxOnCards} density="line" compact />}
        {extraChips}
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
          <div className={cn('flex min-w-0 flex-1', attacked && '[&_h3]:text-xs')}>{name}</div>
          <span className="flex shrink-0 items-center gap-1">
            {plan.oneRow && attacked ? null : <AttackBadges seat={seat} merged />}
            <WalkerForecast seat={seat} short />
            <SeatForecast seat={seat} />
            <Life
              seat={seat}
              life={player.life}
              as="p"
              className="text-2xl leading-6 font-semibold tabular-nums"
              team={team}
              spirit={player.spirit === true}
            />
            {loss}
            {plan.oneRow ? (
              // A column too low for the row of zones: your graveyard, or what another holds, stands for them all, and
              // under an attack the attackers do, so the name keeps its room.
              <PodList
                slot="pod-zones"
                owner={owner}
                label={
                  listed
                    ? `${owner}'s zones, marks and deck, opens the list`
                    : `${owner}'s zones and marks, opens the list`
                }
                title={`Everything about ${owner}`}
                deck={listed ? seat : undefined}
                className={cn(
                  'flex h-6 items-center rounded-lg text-muted-foreground',
                  !attacked && 'border border-border-strong/60 px-1',
                )}
                list={everything}
              >
                {attacked ? (
                  <AttackBadges seat={seat} merged />
                ) : (
                  <ZoneFigure
                    zone={flags.you ? 'graveyard' : 'hand'}
                    ids={flags.you ? graveyard : NO_IDS}
                    count={flags.you ? counts.graveyard : counts.hand}
                    sign
                    coach={flags.you ? graveyardCoach : undefined}
                  />
                )}
              </PodList>
            ) : null}
          </span>
        </div>
        {plan.oneRow ? null : (
          // One press area for the piles: five of a finger's width would not stand side by side in the pod. The library
          // whose list may be looked through stands beside it, so the list is one press away.
          <div className="relative -mx-0.5 flex h-7 shrink-0 items-center gap-1 pointer-coarse:h-9">
            {decked ? <LibraryChip seat={seat} owner={owner} count={counts.library} density="line" /> : null}
            <PodList
              slot="pod-zones"
              owner={owner}
              label={`${owner}'s zones and marks, opens the list`}
              title={`Everything about ${owner}`}
              className={cn(
                'relative flex h-full min-w-0 flex-1 items-center justify-between rounded-lg border border-border-strong/60 text-muted-foreground',
                decked ? 'px-1' : 'px-1.5',
              )}
              list={everything}
            >
              {zones.map(([zone, ids, count]) =>
                (zone === 'command' && count === 0) || (zone === 'library' && decked) ? null : (
                  <ZoneFigure
                    key={zone}
                    zone={zone}
                    ids={ids}
                    count={count}
                    sign
                    coach={zone === 'graveyard' ? graveyardCoach : undefined}
                  />
                ),
              )}
            </PodList>
          </div>
        )}
        {chipsRow ? (
          <PodRow coach={manaCoach} slot="pod-more" owner={owner} className={POD_LINE_H}>
            {sources}
            {mana}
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
  const lands = <LandSummary seat={seat} owner={owner} density="line" short />
  return (
    <section
      {...marks}
      data-variant="panel"
      data-tier={tier}
      // The pod is as high as its column, so its foot is the foot of the player's area.
      style={{ ...seatHueStyle(seat), ...(height === null ? {} : { height }) }}
      className={cn(shell, 'p-2', plan.names ? 'gap-0.5 pb-1' : 'gap-1')}
    >
      {/* Every part above the piles has one height and one place: a figure that changes never moves another. */}
      <div
        data-slot="pod-name-row"
        className="flex h-6.5 min-w-0 shrink-0 items-center justify-between gap-1.5"
      >
        <div className="flex min-w-0 flex-1">{name}</div>
        {/* The attacks at the seat and what the stack does to it stand at the end of its name row; the name gives way to them. */}
        <span className="flex shrink-0 items-center gap-1 empty:hidden">
          <SeatForecast seat={seat} />
          <AttackBadges seat={seat} />
          <WalkerForecast seat={seat} short />
        </span>
      </div>
      <div data-slot="pod-life-row" className="flex h-10 min-w-0 shrink-0 items-center justify-between gap-1">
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
          className="@container grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)] grid-rows-[1.25rem_1.25rem] justify-items-end overflow-hidden has-[[data-hours]]:[&_[data-word=left]]:hidden"
        >
          {/* A figure or a clock the line cannot hold beside a forecast wraps out of it whole: the empty first item lets even the only one go. */}
          <span className="flex h-5 min-w-0 flex-wrap items-center justify-end gap-x-2 overflow-hidden *:h-5">
            {handChips}
          </span>
          <span className="flex h-5 min-w-0 flex-row-reverse flex-wrap items-center gap-x-1 overflow-hidden *:h-5 before:content-['']">
            {timers}
          </span>
        </div>
      </div>
      {words === '' ? null : <p className="sr-only">{words}</p>}
      {/* A note (a mulligan, a loss, a boss's phases) is whole words on lines of its own; the plan keeps its room. */}
      <div data-slot="pod-status" className="grid shrink-0 content-start gap-1 empty:hidden">
        {notes}
      </div>
      {/* The mana keeps its lines with or without any, so tapping a land moves nothing: what the seat could still make,
          then what floats; on one line the lands' button stands last among the marks. */}
      <div {...manaCoach} data-slot="pod-mana" className="grid shrink-0 grid-cols-[minmax(0,1fr)]">
        {plan.manaLines === 2 ? (
          <>
            <PodRow slot="mana-sources-row" owner={owner} className="h-6">
              {sources}
            </PodRow>
            <PodRow slot="mana-slot" owner={owner} className="h-6">
              {lands}
              {mana}
            </PodRow>
          </>
        ) : (
          <PodRow slot="mana-slot" owner={owner} className="h-6">
            {sources}
            {mana}
            {plan.marks === 0 ? extraChips : null}
          </PodRow>
        )}
      </div>
      {plan.commander ? (
        <SeatCommander
          owner={owner}
          commanders={player.commanders ?? []}
          zone={player.command.cards ?? NO_IDS}
          tax={chips.tax}
        />
      ) : null}
      <SeatPiles
        owner={owner}
        graveyard={graveyard}
        exile={exile}
        graveyardCoach={graveyardCoach}
        command={
          !flags.you && commandSlot && !plan.commander ? { ids: commanders, tax: chips.tax } : undefined
        }
        list={plan.list}
        names={plan.names}
      />
      {/* The marks grow up from the foot of the pod and take their room from the end of the list. */}
      {plan.marks > 0 ? (
        <PodRow slot="pod-marks" owner={owner} lines={plan.marks} folds>
          {extraChips}
        </PodRow>
      ) : null}
    </section>
  )
})
