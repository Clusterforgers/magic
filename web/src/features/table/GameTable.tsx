import { memo, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { CSSProperties } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { useFullBleed } from '@/components/appChrome'
import { useGame, usePlay } from '@/features/game/gameContext'
import { SOUNDS_BY_DEFAULT, useSoundCues } from '@/features/sound/useSoundCues'
import type { PlayerId } from '@/protocol/generated'
import type { CardSize } from './cardSize'
import { BoardContexts } from './BoardContexts'
import { BlockedTell } from './BlockedTell'
import { CombatProviders } from './combat/CombatProviders'
import { ControlsDock, ControlsSlotProvider } from './ControlsDock'
import { FxContext } from './fx/hooks'
import { FxTravel } from './fx/FxTravel'
import { FxStrikes } from './fx/FxStrikes'
import { EFFECTS_BY_DEFAULT, useTableFx } from './fx/useTableFx'
import { HandDock } from './HandDock'
import { MomentsContext } from './moment/store'
import { useTableMoments } from './moment/useTableMoments'
import { CARD_PREVIEW, COMBAT_OVERLAY, LEXICON, loadLater, MOMENTS, TALK_LAYER, TOUR } from './later'
import { ManualMenuProvider } from './manual/ManualMenuProvider'
import {
  alliesBandPx,
  controlsWidth,
  handGrowMost,
  planTable,
  podColumnPx,
  podScale,
  shortPhone,
  sidePanelRows,
  ZONE_GAP_PX,
} from './layout'
import type { TableMode } from './layout'
import { PodScaleContext } from './podRoom'
import { useLetGo, useTableArrows } from './prompt/useTableArrows'
import { ChoiceOverlayProvider } from './prompt/ChoiceOverlayProvider'
import { createMarksStore, MarksContext } from './prompt/marks'
import { followDecisions } from './prompt/opening'
import { PromptHost } from './prompt/PromptHost'
import { HomeSlotsProvider } from './prompt/useDecisionHome'
import { createPreviewStore, PreviewContext } from './preview'
import { Opponents, SeatArea } from './Seats'
import { BossSide, PartySide } from './BossLayout'
import {
  bossSidesKey,
  defaultFocusOf,
  handSeat,
  parseBossSides,
  seatCountOf,
  teamIsOut,
  turnLeft,
} from './selectors'
import { AskMarks } from './prompt/detail/AskMarks'
import { DecisionSheet } from './prompt/detail/DecisionSheet'
import { SharedStrip } from './SharedStrip'
import { useSideFolded } from './sideFold'
import { SideProvider } from './sideState'
import { StopControlsProvider } from './stops/stopControls'
import { SidePanelMount, SideSheet, SideTabs } from './SideTabs'
import { TableGrid } from './TableGrid'
import { useBoardSplit } from './useBoardSplit'
import { handIdle } from './handIdle'
import { useTheirHead } from './useTheirHead'
import { noteResize } from './resizeSettle'
import { noteScreen } from '@/net/clientErrors'
import { foldsLands } from './boardSplit'
import {
  AttackLinesContext,
  FOLD_LANDS_BY_DEFAULT,
  SpectatorControlsContext,
  TableOptionsContext,
} from './tableOptions'
import { TopBar } from './TopBar'
import { useViewport } from './useViewport'
import { useWatching } from './watching/useWatching'
import { WatchDock } from './watching/WatchDock'

/**
 * The table: exactly the window, never scrolling, in the regions of `TableGrid`. A top bar with the turn badge and the
 * menu; your opponents above and your board below a shared strip with the stack and the prompt; your hand along the
 * bottom edge with the pass controls at its right; the log, chat and stack beside it. Up to 4 seats it opens in grid
 * mode if a board column is at least 280 px wide, otherwise in focus mode, and the menu switches either. It reads the
 * game with `usePlay` and acts through `useGame().session`.
 */
/** In place of the pass controls for a spectator, who has nothing to answer: the page's own controls, else the sides. */
function SpectatorControls() {
  const controls = useContext(SpectatorControlsContext)
  const watching = useWatching()
  return controls ?? (watching === null ? null : <WatchDock watching={watching} />)
}

const Table = memo(function Table() {
  const options = useContext(TableOptionsContext)
  const foot = options.foot ?? 0
  const viewport = useViewport(options.viewport, foot)
  useFullBleed()
  const { session } = useGame()
  useSoundCues(session.store, options.sounds ?? SOUNDS_BY_DEFAULT)
  const { seat, seatCount, ready, spectator, out } = usePlay(
    useShallow((state) => ({
      seat: state.seat,
      seatCount: seatCountOf(state),
      ready: state.view !== null,
      spectator: state.view?.spectator === true,
      out: teamIsOut(state),
    })),
  )
  // A spectator holds no seat, so the table is drawn from the first seat's side, its hand face down; a replay holds the
  // seat it is seen from.
  const viewer = spectator && (seat === null || seat >= seatCount) ? 0 : (seat ?? 0)
  const lastFollowed = useRef<PlayerId | null>(null)
  const followed = usePlay((state) => defaultFocusOf(state, lastFollowed.current))
  useLayoutEffect(() => {
    lastFollowed.current = followed
  }, [followed])
  const active = usePlay((state) => (turnLeft(state) ? null : (state.view?.turn.active ?? null)))
  // The hand of the player the viewer controls this turn, else the viewer's own (CR 722).
  const handFrom = usePlay((state) => handSeat(state, viewer))
  // A hand dock with nothing in it is a slim bar in boss mode (`HAND_SLIM_PX`).
  const handEmpty = usePlay((state) => handIdle(state, handFrom))
  const [mode, setMode] = useState<TableMode | undefined>(options.mode)
  const sideFolded = useSideFolded()
  const [chosen, setChosen] = useState<PlayerId | null>(options.focus ?? null)
  const follow = useCallback(() => setChosen(null), [])
  const [previews] = useState(createPreviewStore)
  const [marks] = useState(createMarksStore)
  // A seat's decision brings its marks in its own update; a spectator is asked nothing.
  useLayoutEffect(
    () => (spectator ? undefined : followDecisions(marks, session.store)),
    [marks, session, spectator],
  )
  // A fight against a boss opens in boss mode: the boss's side on top, the party together at the bottom.
  const sidesKey = usePlay(bossSidesKey)
  const sides = useMemo(() => parseBossSides(sidesKey), [sidesKey])
  const table = useMemo(
    () =>
      planTable({
        viewport,
        seatCount,
        viewer,
        mode,
        focus: chosen ?? followed,
        active,
        sides,
        sideFolded,
        handSlim: handEmpty,
      }),
    [viewport, seatCount, viewer, mode, chosen, followed, active, sides, sideFolded, handEmpty],
  )
  const { seats: plan } = table
  // In boss mode the boss's side is above and the party below, so attacks at players are lines too, strong for the party.
  const party = useMemo(
    () => (plan.mode === 'boss' ? [plan.viewer, ...plan.allies] : null),
    [plan.mode, plan.viewer, plan.allies],
  )
  const [head, setHead] = useState(0)
  // Steps of 8 px, so a pod that grows by a pixel does not move the boards.
  // A head measured anew moves both rows, as a resize does: the boards fit afresh instead of holding the size of the
  // rows drawn before the pods were measured.
  const headNow = useRef(0)
  const onHead = useCallback((px: number) => {
    const next = Math.ceil(px / 8) * 8
    if (next !== headNow.current) noteResize(performance.now())
    headNow.current = next
    setHead(next)
  }, [])
  const section = useRef<HTMLElement>(null)
  useTheirHead(section, onHead, `${ready}|${plan.shape}|${plan.boards.join(',')}`)
  const regions = useBoardSplit(table.regions, plan, 0, head, 0)
  // A phone shows one opponent's board: one pressed for a look gives way as the next turn begins, or the player whose
  // turn it is would act out of sight. A wide table keeps it until Follow the turn is chosen.
  const small = regions.phone || regions.landscape
  const turn = usePlay((state) => state.view?.turn.number ?? null)
  const lookedAt = useRef(turn)
  useEffect(() => {
    if (small && lookedAt.current !== null && lookedAt.current !== turn) follow()
    lookedAt.current = turn
  }, [small, turn, follow])
  const size: CardSize = plan.compact ? 'compact' : 'normal'
  // A crash report says which table it happened at.
  const screenHint = `table ${plan.mode} ${seatCount} seats${regions.phone ? ' phone' : ''}`
  useEffect(() => {
    noteScreen(screenHint)
    return () => noteScreen(null)
  }, [screenHint])
  useEffect(loadLater, [])
  useTableArrows()
  useLetGo()
  // A short phone keeps the boss's pod and the party's strip to one line each, so your row keeps a band of your cards.
  const short = regions.phone && shortPhone(regions.main.height)
  const folding = options.foldLands ?? FOLD_LANDS_BY_DEFAULT
  const fx = useTableFx(options.effects ?? EFFECTS_BY_DEFAULT, options.effectsSlow)
  const moments = useTableMoments(options.effects ?? EFFECTS_BY_DEFAULT)
  return (
    <PodScaleContext value={podScale(regions.main)}>
      <AttackLinesContext value={party}>
        <FxContext value={fx}>
          <MomentsContext value={moments}>
            <PreviewContext value={previews}>
              <MarksContext value={marks}>
                <ManualMenuProvider>
                  <StopControlsProvider inBar={table.ladderInBar}>
                    <ControlsSlotProvider form={table.dock}>
                      <section
                        ref={section}
                        aria-label="Game table"
                        data-mode={plan.mode}
                        className="relative h-dvh w-full overflow-clip bg-table"
                        style={
                          {
                            ...(foot === 0 ? null : { height: `calc(100dvh - ${foot}px)` }),
                            ...(fx.slow === 1 ? null : { '--fx-slow': fx.slow }),
                          } as CSSProperties
                        }
                      >
                        <h1 className="sr-only">Game table</h1>
                        {!ready || seat === null ? (
                          <p className="p-6 text-sm text-muted-foreground">Waiting for the table…</p>
                        ) : (
                          <SideProvider kind={regions.side} foldable={regions.foldable}>
                            <HomeSlotsProvider
                              phone={regions.phone}
                              small={regions.phone || regions.landscape}
                            >
                              <BoardContexts phone={regions.phone}>
                                {/* The opening hand floats in the overlay at every table but a phone's, upright or on its side: a
                                  phone's low room holds no row of cards with its answers, so the hand stays in its dock. */}
                                <ChoiceOverlayProvider
                                  phone={regions.phone}
                                  viewport={viewport}
                                  opening={!regions.landscape}
                                  every={regions.side !== 'column'}
                                  small={regions.phone || regions.landscape}
                                >
                                  <TableGrid
                                    regions={regions}
                                    foot={foot}
                                    bar={
                                      <TopBar
                                        mode={plan.mode}
                                        onMode={setMode}
                                        bossFight={sides !== null}
                                        pinnedFocus={chosen !== null}
                                        onFollow={follow}
                                        stopsInMenu={false}
                                        compact={regions.landscape}
                                      />
                                    }
                                    opponents={
                                      plan.shape === 'boss' ? (
                                        <BossSide
                                          plan={plan}
                                          size={size}
                                          pod={table.opponentPod}
                                          card={regions.party?.minionCard ?? regions.party?.bossCard}
                                          lead={regions.party?.leadCard}
                                          columns={regions.party?.columns}
                                          onFocusSeat={setChosen}
                                          oneRow={regions.phone}
                                          fold={short}
                                        />
                                      ) : (
                                        <Opponents
                                          plan={plan}
                                          size={size}
                                          pod={table.opponentPod}
                                          onFocusSeat={setChosen}
                                          foldLands={regions.phone && foldsLands(plan, folding, true)}
                                          room={table.regions.opponents + table.regions.own}
                                        />
                                      )
                                    }
                                    shared={
                                      <SharedStrip
                                        inset={
                                          table.pod === 'aside' ? podColumnPx(regions.main) + ZONE_GAP_PX : 0
                                        }
                                      />
                                    }
                                    own={
                                      plan.shape === 'boss' ? (
                                        <PartySide
                                          plan={plan}
                                          size={size}
                                          pod={table.pod}
                                          band={
                                            regions.party?.band ?? alliesBandPx(regions, plan.allies.length)
                                          }
                                          shares={regions.party?.shares}
                                          phone={regions.phone}
                                          short={short}
                                        />
                                      ) : (
                                        <SeatArea
                                          seat={plan.viewer}
                                          size={size}
                                          facing="near"
                                          pod={table.pod}
                                          liftPod
                                          foldLands={foldsLands(plan, folding, regions.phone)}
                                          oneRow={regions.phone}
                                        />
                                      )
                                    }
                                    hand={
                                      <HandDock
                                        seat={handFrom}
                                        growMost={handGrowMost(regions)}
                                        peek={regions.phone}
                                      />
                                    }
                                    controls={spectator || out ? <SpectatorControls /> : <ControlsDock />}
                                    side={<SideTabs />}
                                    sidePanel={
                                      <SidePanelMount
                                        rows={sidePanelRows(regions)}
                                        loweredRows={sidePanelRows(regions, true)}
                                      />
                                    }
                                    // Inside the grid's own stacking context, so the lines run under the shared strip and above the boards.
                                    overlay={
                                      <>
                                        <COMBAT_OVERLAY.Part />
                                        <AskMarks />
                                      </>
                                    }
                                    sheet={spectator ? null : <DecisionSheet phone={regions.phone} />}
                                    podCorner={
                                      table.pod === 'aside' && plan.shape !== 'boss'
                                        ? podColumnPx(regions.main) + ZONE_GAP_PX
                                        : 0
                                    }
                                  />
                                  {/* Once at the table: the prompt draws into the decision's home (`useDecisionHome`). */}
                                  {spectator ? null : <PromptHost />}
                                </ChoiceOverlayProvider>
                              </BoardContexts>
                              <SideSheet />
                            </HomeSlotsProvider>
                            <TALK_LAYER.Part />
                            <TOUR.Part />
                          </SideProvider>
                        )}
                        {/* `data-beside`: what comes and goes beside the table has a parent of its own. As its sibling
                            it would make the table the last child and not, and the browser style all of it again. */}
                        <div data-beside="" className="contents">
                          <FxTravel />
                          <FxStrikes />
                        </div>
                      </section>
                    </ControlsSlotProvider>
                  </StopControlsProvider>
                  <div data-beside="" className="contents">
                    <CARD_PREVIEW.Part />
                    <BlockedTell />
                    <MOMENTS.Part
                      aside={
                        Math.max(0, viewport.width - regions.main.width) +
                        (regions.landscape ? controlsWidth(regions) : 0)
                      }
                    />
                    <LEXICON.Part />
                  </div>
                </ManualMenuProvider>
              </MarksContext>
            </PreviewContext>
          </MomentsContext>
        </FxContext>
      </AttackLinesContext>
    </PodScaleContext>
  )
})

/** The table inside the stores its combat marks share (`combat/CombatProviders`). */
export const GameTable = memo(function GameTable() {
  return (
    <CombatProviders>
      <Table />
    </CombatProviders>
  )
})
