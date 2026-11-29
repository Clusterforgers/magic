import { useSeatAnchor } from '@/features/learn/seatAnchors'
import { ChevronDown, Crosshair, GhostIcon } from 'lucide-react'
import { memo, useContext, useRef, useState } from 'react'
import { BossBarContext } from './campaign/useBossAbilities'
import type { MouseEvent } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { describeLoss } from '@/features/game/outcome'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { DamageChips, TaxChips, useCommanderChips } from './CommanderChips'
import { cornerHeight, podIsCramped, podIsTight } from './cornerFit'
import { useEnchantChips } from './enchantChips'
import { EnchantChips } from './EnchantChips'
import { useDefender } from './combat/defender'
import type { DefenderState } from './combat/defender'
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
import { CommanderPortrait } from './CommanderPortrait'
import { LandSummary } from './LandSummary'
import { ZoomButton } from './boardZoom'
import {
  ACTIVE_EDGE,
  AwayMark,
  CountChip,
  PriorityDot,
  SEAT_EDGE,
  SEAT_LIFE,
  SeatDot,
  seatHueStyle,
  YOUR_TURN_EDGE,
} from './PodParts'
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
import { useBoxHeight } from './useBoxHeight'
import { useEdgeFade } from './useEdgeFade'
import { SeatCorner } from './SeatCorner'
import { LibraryTopChip } from './LibraryTopChip'
import { RevealedChip } from './RevealedChip'
import { RingChip } from './RingChip'
import { SpeedChip } from './SpeedChip'
import { PlayerCounterChips } from './PlayerCounterChips'
import { PlayerEffectChips } from './PlayerEffectChips'
import { CompanionChip } from './CompanionChip'
import { LibraryChip } from './DeckListDialog'
import { StickerSheetsChip } from './StickerSheetsChip'
import { ZoneButton } from './ZoneButton'
import { TurnTimeMark } from './TurnTimeMark'
import { TeamBadge } from '@/components/TeamBadge'
import { memberNames } from '@/lib/teams'
import { useSeatTeam } from './teamLife'
import type { SeatTeam } from './teamLife'
import { BossChip, BossTrack, SpiritMark } from './campaign/CampaignMarks'
import { WaitingMark } from './WaitingMark'

interface SeatPanelProps {
  seat: PlayerId
  /** `panel` is the pod for a column 168 px wide; `line` is one row, for a column of boards or a narrow window. */
  variant?: 'panel' | 'line'
  /** A line keeps its figures to one row under the name, scrolling sideways where they do not fit (a grid of opponents). */
  oneRow?: boolean
  /** A `oneRow` line keeps to its name row, a toggle beside the life showing its figures (a short phone's boss). */
  fold?: boolean
}

/** How a pod reads while an attack is aimed: a seat that may be attacked has an outline, the one chosen a filled one. */
function defenderClass(state: DefenderState | undefined): string | undefined {
  if (state === undefined) return undefined
  return state === 'chosen'
    ? 'cursor-pointer bg-primary/10 outline-2 outline-primary'
    : 'cursor-pointer outline-1 outline-primary/40 hover:outline-2 hover:outline-primary'
}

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
 * shared total large and the teammate's pod shows it small, marked "shared".
 */
function Life({ seat, life, as, className, team, spirit = false }: LifeProps) {
  const shared = team != null && team.life !== 'own'
  const small = team?.life === 'teammate'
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
 * a list of `active` and `priority`. The active seat has a 3 px edge inside the pod, yours the your-turn glow with it,
 * and a seat that holds priority without the turn has a dot beside its name. As a `panel` it fits a column 168 px wide, with the
 * commander beside the chips; as a `line` it keeps to one row of the essentials and wraps the chips only when the
 * row is too narrow.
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
  // The blocks above the corner: its room is the column less these (the column is measured by `PodColumn`).
  const above = useRef<HTMLDivElement>(null)
  const aboveHeight = useBoxHeight(above)
  const topScroll = useRef<HTMLDivElement>(null)
  useEdgeFade(topScroll)
  // The chips a cramped column lays under the corner, which the corner leaves room for, so the column never scrolls.
  const below = useRef<HTMLDivElement>(null)
  const belowHeight = useBoxHeight(below)
  const room = usePodRoom()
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
        thumbs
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
  // The glow carries its own ring and edge, so it stands in for the ring classes instead of adding to them.
  const ring = cn(
    flags.cue ? YOUR_TURN_EDGE : cn('ring-1 ring-foreground/10', flags.active && ACTIVE_EDGE),
    attacked && ATTACKED_EDGE,
  )
  const line = variant === 'line'
  const mana = <LiveManaPool pool={player.mana} />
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
  // The name keeps its width and the chips after it wrap to a second line, so a narrow pod never cuts the name; a
  // two-line pod (`oneRow`) keeps the name line to one row instead: the name is cut short, its title the whole name.
  const name = (
    <div
      data-slot="pod-name"
      className={cn('flex min-w-0 items-center gap-x-1.5 gap-y-0.5', oneRow ? 'flex-nowrap' : 'flex-wrap')}
    >
      <SeatDot seat={seat} />
      <h3 title={owner} className="truncate font-display text-sm leading-5 font-semibold">
        {owner}
      </h3>
      {/* A pod column's name row keeps one line, as in a duel: its badge is the dot and the number. */}
      {team === null || !team.badge ? null : <TeamBadge team={team.team} size={line ? 'chip' : 'mini'} />}
      {player.boss ? <BossChip compact={!line} /> : null}
      {player.spirit ? <SpiritMark compact={line} /> : null}
      {defender.state === 'chosen' ? (
        <Crosshair aria-hidden="true" className="size-3.5 shrink-0 text-primary" />
      ) : null}
      {flags.you ? (
        <span
          data-slot="you-mark"
          className={cn('shrink-0 text-xs text-muted-foreground', line && '@max-sm:hidden')}
        >
          you
        </span>
      ) : null}
      {showsPriorityDot(flags.active, flags.priority) ? (
        <PriorityDot label={priorityName(owner, flags.you)} />
      ) : null}
      {away ? <AwayMark /> : null}
      <WaitingMark seat={seat} />
      {line ? <ZoomButton seat={seat} owner={owner} /> : null}
    </div>
  )

  if (line) {
    const hand =
      theirHand === null ? (
        <CountChip zone="hand" count={counts.hand} density="line" />
      ) : (
        <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" />
      )
    const grave = (
      <ZoneButton
        zone="graveyard"
        owner={owner}
        ids={graveyard}
        density="line"
        thumbs={!oneRow}
        coach={graveyardCoach}
      />
    )
    return (
      <section
        {...marks}
        data-variant="line"
        style={seatHueStyle(seat)}
        className={cn(
          '@container relative plaque flex min-w-0 flex-col gap-1 rounded-xl px-2 text-card-foreground',
          oneRow ? 'py-0.5' : 'py-1',
          ring,
          eliminated && 'border-l-4 border-destructive',
          player.boss ? 'border-2 border-boss' : SEAT_EDGE,
          defenderClass(defender.state),
        )}
      >
        <div className={cn('flex min-w-0 gap-x-2 gap-y-1', oneRow ? 'flex-col' : 'flex-wrap items-center')}>
          {/* The name and life keep one line where the pod is wide enough: the figures after them wrap first, so a team chip
              never runs into the life beside it. */}
          <div className="flex min-w-fit flex-1 items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-2">
              <CommanderPortrait ids={commanders} className={oneRow ? 'size-6' : 'size-8'} />
              {name}
            </div>
            <div className="flex shrink-0 items-center gap-1.5">
              {/* A two-line pod keeps the hand and the graveyard beside the life, in view while its figures' row scrolls. */}
              {oneRow ? (
                <div
                  role="group"
                  aria-label={`${owner}'s hand and graveyard`}
                  data-slot="pod-key"
                  className="flex items-center gap-1"
                >
                  {hand}
                  {grave}
                </div>
              ) : null}
              <AttackBadges seat={seat} />
              <SeatForecast seat={seat} />
              <WalkerForecast seat={seat} />
              <LifeForecast seat={seat} />
              <Life
                seat={seat}
                life={player.life}
                as="span"
                // Two lines of a crowded grid's pod are as high as its figures' row: the life keeps its size on a 24 px line.
                className={cn('text-2xl font-semibold tabular-nums', oneRow && 'leading-6')}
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
          {/* One row of figures: a crowded grid keeps every pod two lines high, so the boards under them keep their room. */}
          <div
            data-slot={oneRow ? 'pod-figures' : undefined}
            className={
              folded
                ? 'hidden'
                : oneRow
                  ? 'flex min-w-0 items-center gap-1 overflow-x-auto [scrollbar-width:none] [mask-image:linear-gradient(to_right,black_calc(100%-1rem),transparent)] *:shrink-0'
                  : 'contents'
            }
          >
            {/* The lands lead the row: their chip and what they leave untapped stay in view however many figures follow (a phone, whose lands show it, keeps the chip). */}
            {oneRow ? (
              <>
                <LandSummary seat={seat} owner={owner} density="line" />
                <UntappedSources seat={seat} className="flex-nowrap max-sm:hidden" />
              </>
            ) : null}
            <div
              role="group"
              aria-label={`${owner}'s zones`}
              className={cn(
                'flex max-w-full min-w-0 items-center gap-1',
                oneRow ? 'max-w-none shrink-0' : 'flex-wrap',
              )}
            >
              {timers}
              {oneRow ? null : hand}
              <LibraryChip seat={seat} owner={owner} count={counts.library} density="line" />
              {flags.you ? <LibraryTopChip player={player} /> : null}
              <RevealedChip owner={owner} player={player} density="line" />
              <RingChip owner={owner} player={player} density="line" />
              <SpeedChip owner={owner} player={player} density="line" />
              <PlayerCounterChips owner={owner} player={player} density="line" />
              <PlayerEffectChips owner={owner} player={player} density="line" />
              <CompanionChip owner={owner} player={player} />
              <StickerSheetsChip player={player} />
              {counts.attractions > 0 ? (
                <CountChip zone="attractions" count={counts.attractions} density="line" />
              ) : null}
              {counts.contraptions > 0 ? (
                <CountChip zone="contraptions" count={counts.contraptions} density="line" />
              ) : null}
              {oneRow ? null : <LandSummary seat={seat} owner={owner} density="line" />}
              {oneRow ? null : grave}
              <ZoneButton zone="exile" owner={owner} ids={exile} density="line" thumbs={!oneRow} />
              {commanders.length > 0 ? (
                <ZoneButton zone="command" owner={owner} ids={commanders} density="line" thumbs={!oneRow} />
              ) : null}
              {satchel}
            </div>
            {/* The status flows on after the zones in the same lines, so a pod head takes as few lines as its width allows. */}
            <div
              data-slot="pod-status"
              className={cn(
                'contents empty:hidden',
                oneRow && '*:shrink-0 *:flex-nowrap *:whitespace-nowrap',
              )}
            >
              {/* A phone keeps the pod to its figures: the lands under it show what is untapped. */}
              {oneRow ? null : <UntappedSources seat={seat} className="max-sm:hidden" />}
              {mana}
              <TaxChips chips={chips.tax} density="line" />
              <DamageChips chips={chips.damage} density="line" />
              <EnchantChips chips={enchants} density="line" />
              {notes}
            </div>
          </div>
        </div>
        {words === '' ? null : <p className="sr-only">{words}</p>}
      </section>
    )
  }

  // A short column folds the other chips into the pool's row, so the corner keeps the room for its pictures.
  const tight = podIsTight(room.height)
  // A column too short for the least picture under even the tight blocks keeps only the name row and life above the
  // corner; the pool, the untapped sources and the other chips lie under it, where the column scrolls to them.
  const cramped = podIsCramped(room.height)
  // Beside the life the hand and library are quiet figures without a chip's background.
  const handChips = (
    <>
      {theirHand === null ? (
        <CountChip zone="hand" count={counts.hand} density="tile" />
      ) : (
        <ZoneButton zone="hand" owner={owner} ids={theirHand} density="line" />
      )}
      <LibraryChip seat={seat} owner={owner} count={counts.library} density="tile" />
      <LandSummary seat={seat} owner={owner} density="tile" />
    </>
  )
  const extraChips = (
    <>
      {flags.you ? <LibraryTopChip player={player} /> : null}
      {satchel}
      <RevealedChip owner={owner} player={player} density="line" />
      <RingChip owner={owner} player={player} density="line" />
      <SpeedChip owner={owner} player={player} density="line" />
      <PlayerCounterChips owner={owner} player={player} density="line" />
      <PlayerEffectChips owner={owner} player={player} density="line" />
      <CompanionChip owner={owner} player={player} />
      <StickerSheetsChip player={player} />
      {counts.attractions > 0 ? (
        <CountChip zone="attractions" count={counts.attractions} density="line" />
      ) : null}
      {counts.contraptions > 0 ? (
        <CountChip zone="contraptions" count={counts.contraptions} density="line" />
      ) : null}
      {/* One damage chip is the figure alone; with several each keeps the name of its commander. */}
      <DamageChips
        chips={chips.damage}
        density="line"
        compact={chips.damage.length === 1}
        className="max-w-full"
      />
      <TaxChips chips={taxLoose} density="line" className="max-w-full" />
      <EnchantChips chips={enchants} density="line" />
    </>
  )
  return (
    <section
      {...marks}
      data-variant="panel"
      data-tight={tight || undefined}
      style={seatHueStyle(seat)}
      className={cn(
        '@container relative flex min-w-0 flex-col gap-2 plaque rounded-xl p-2 text-card-foreground',
        // The column's height caps the pod: the blocks above the corner give way and scroll, so the zones stay in view.
        // A cramped pod keeps its name row and life over the corner, and the column scrolls to the chips under it.
        !cramped && 'max-h-full',
        ring,
        eliminated && 'border-l-4 border-destructive',
        player.boss ? 'border-2 border-boss' : SEAT_EDGE,
        defenderClass(defender.state),
      )}
    >
      {/* Everything above the corner: its height does not depend on how the corner is drawn, so the corner can be sized by it.
          It is measured inside its scroller, at its whole height, however much of it the column shows. */}
      <div ref={topScroll} data-slot="pod-top-scroll" className="fade-scroll min-h-0 shrink">
        <div ref={above} data-slot="pod-top" className="grid grid-cols-[minmax(0,1fr)] content-start gap-2">
          {/* The name has the whole width; under it the clocks and the hand and library stand beside the life figure,
            at its right, so the largest figure never shares a row with words that could run into it. */}
          <header className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-2 gap-y-1">
            <div
              data-slot="pod-name-row"
              className="col-span-full flex min-w-0 flex-wrap items-center justify-between gap-x-2 gap-y-1"
            >
              {name}
              {/* The attacks at the seat and what they would do stand at the end of its name row, clear of the figures
                  beside the life. */}
              <span className="ml-auto flex shrink-0 items-center gap-1 empty:hidden">
                <AttackBadges seat={seat} />
                <WalkerForecast seat={seat} short />
                <LifeForecast seat={seat} />
              </span>
            </div>
            <div
              data-slot="pod-meta"
              className="flex min-w-0 flex-wrap content-center items-center gap-x-2 gap-y-0.5 self-stretch"
            >
              {handChips}
              {timers}
            </div>
            <div className="flex items-center gap-1.5 justify-self-end">
              <SeatForecast seat={seat} />
              <Life
                seat={seat}
                life={player.life}
                as="p"
                // The display face's figures reach 2 px under a `leading-none` line: the padding keeps them inside the
                // blocks' scroller, which would otherwise scroll and fade for them.
                className={cn('pb-0.5', cramped ? 'text-3xl font-semibold tabular-nums' : 'text-life')}
                team={team}
                spirit={player.spirit === true}
              />
            </div>
            {cramped ? null : (
              <div {...manaCoach} className="col-span-full grid grid-cols-[minmax(0,1fr)] gap-0.5">
                {/* Room for the pool is kept under the name, so nothing moves when mana floats. */}
                <div
                  data-slot="mana-slot"
                  className={cn('min-h-5', tight && 'flex flex-wrap items-center gap-1')}
                >
                  {mana}
                  {tight ? extraChips : null}
                </div>
                <UntappedSources seat={seat} />
              </div>
            )}
          </header>
          {words === '' ? null : <p className="sr-only">{words}</p>}
          <div data-slot="pod-status" className="grid content-start gap-1 empty:hidden">
            {notes}
          </div>
          {tight ? null : (
            <div data-slot="pod-counts" className="flex flex-wrap gap-1 empty:hidden">
              {extraChips}
            </div>
          )}
        </div>
      </div>
      <SeatCorner
        owner={owner}
        graveyardCoach={graveyardCoach}
        graveyard={graveyard}
        exile={exile}
        commanders={commanders}
        inDock={flags.you}
        commandSlot={commanderGame && (player.commanders?.length ?? 0) > 0}
        tax={taxOnCards}
        height={cornerHeight(room.height, aboveHeight, cramped ? belowHeight : null)}
        card={room.card}
      />
      {/* Always in the page, so it is measured from the start; empty (and hidden) unless the column is cramped. One row
          that scrolls sideways, its end fading, so the cramped column keeps one line of chips under the corner. */}
      <div
        ref={below}
        data-slot="pod-more"
        className="flex shrink-0 items-center gap-1 overflow-x-auto overscroll-x-contain pe-4 whitespace-nowrap [&>*]:shrink-0 [mask-image:linear-gradient(to_right,black_calc(100%-1rem),transparent)] [scrollbar-width:none] empty:hidden"
      >
        {cramped ? (
          <>
            {mana}
            <UntappedSources seat={seat} />
            {extraChips}
          </>
        ) : null}
      </div>
    </section>
  )
})
