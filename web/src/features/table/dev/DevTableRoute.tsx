import { useSearch } from '@tanstack/react-router'
import { useEffect, useMemo, useState } from 'react'
import { cardsApi } from '@/net/cards'
import { devNews } from './newsScene'
import { useDevTalk } from '@/features/chat/dev/talkScene'
import { GameContext } from '@/features/game/gameContext'
import { GameOver } from '@/features/game/GameOver'
import { GameTable } from '@/features/table/GameTable'
import { CardsApiContext } from '@/features/table/cardsContext'
import { setDetailFetcher } from '@/features/table/printed'
import { TableOptionsContext } from '@/features/table/tableOptions'
import { DelveContentContext } from '../campaign/useBossAbilities'
import { DEV_BOSS_CONTENT } from './bossContent'
import { DevFxControls } from './DevFxControls'
import { DevMoments } from './DevMoments'
import { DevScript } from './DevScript'
import { DevTurnChange } from './DevTurnChange'
import { devDeckLists, devSeenCards } from './deckListScene'
import { doingApi, doingDetail } from './doingCards'
import { fixtureGame } from './devGame'
import { FIXTURE_MARKER, buildFixture } from './fixture'
import { FRONT_OF, SHOWCASE_NAMES, fetchRealIds } from './realCards'
import type { RealIds } from './realCards'
import { printedDetail, STATES_BASE_PERMANENTS, withStates } from './states'
import { roomDetail, roomsApi } from './roomsScene'
import { revealApi } from './momentScene'
import { parseStopSpec } from './stopSpec'
import { menuCandidates, useOpenDevMenu } from '../manual/devMenu'
import { useOpenDevPanel } from '../manual/panel/devPanel'
import { showLexicon } from '../lexicon/lexiconStore'
import { holdTipStore } from '../holdTip'
import { tourStore } from '../tour/tourStore'
import { TOUR } from '../tour/tourSteps'
import { setSideFolded } from '../sideFold'

/** The oracle ids of the fixture's cards from the server (`?cards=real`), read once; none until they arrive. */
function useRealIds(
  on: boolean,
  seats: number,
  hand: number | undefined,
  states: boolean,
): RealIds | undefined {
  const [ids, setIds] = useState<RealIds | undefined>(undefined)
  useEffect(() => {
    if (!on) return
    let live = true
    const table = states
      ? withStates(buildFixture({ seats, hand, permanents: STATES_BASE_PERMANENTS }))
      : buildFixture({ seats, hand })
    const names = table.view.objects.map((object) => object.name)
    void fetchRealIds(cardsApi, [...names, ...SHOWCASE_NAMES, ...Object.values(FRONT_OF)]).then((found) => {
      if (live) setIds(found)
    })
    return () => {
      live = false
    }
  }, [on, seats, hand, states])
  return on ? ids : undefined
}

/** Opens the tour at a step (`?tour=`) and the lexicon at a search (`?lexicon=`) once the table is up. */
function useDevHelp(tour: string | undefined, lexicon: string | undefined): void {
  useEffect(() => {
    if (tour === undefined) return
    if (tour === 'hold') {
      holdTipStore.setState({ told: true })
      return
    }
    const step = TOUR.findIndex((each) => each.id === tour)
    tourStore.setState({ step: Math.max(0, step) })
  }, [tour])
  useEffect(() => {
    if (lexicon !== undefined) showLexicon(lexicon === '1' ? '' : lexicon)
  }, [lexicon])
}

/**
 * `/dev/table?seats=2|4|12&mode=grid|focus&focus=<seat>&prompt=priority&turn=you&fx=damage&bar=1&slow=5&preview=3000`: the
 * real table over a fixture game, for looking at it. `prompt` names a decision from `dev/prompts.ts` for the viewer to
 * face; answering it clears it. `turn=you` makes it the viewer's own turn, `turn=left` has the active seat leave the game, and `step=main2` (any step's name) puts the
 * turn in that step, to look at the theme of its phase. `fx` plays one of the moves of `dev/fxScenarios.ts` once the
 * page has loaded (the Effects bar plays them again; it is folded behind one button, and `bar=1` opens it) and `slow`
 * stretches the table effects, so one can be looked at before it is gone; `newturn=1` passes the turn to the other side
 * once, for the turn banner and badge. `preview` is how many milliseconds the table takes to
 * answer a preview of blocks or attacks (120 when missing), so "Checking outcome…" can be looked at. `stops` lights stops
 * (`own:main1,opp:end:keep`: side, step, and `keep` for a lasting one) and `fc=next|held` sets Full Control; the
 * ladder and the toggle then answer as a server would. `decks=public|hidden` tells the deck lists of `dev/deckListScene.ts`.
 */
export function DevTableRoute() {
  const {
    seats,
    board,
    mode,
    focus,
    prompt,
    turn,
    step,
    hand,
    satchel,
    fx,
    newturn,
    bar,
    slow,
    preview,
    stops,
    fc,
    away,
    rules,
    boss,
    spirit,
    rework,
    bare,
    phased,
    alone,
    watch,
    hides,
    watched,
    takeback,
    news,
    goback,
    decks,
    cards,
    states,
    equip,
    reveal,
    counters,
    pod,
    crowd,
    far,
    doing,
    holds,
    standing,
    names,
    moments,
    shown,
    menu,
    panel,
    tour,
    lexicon,
    teams,
    result,
    permanents,
    script,
    side,
    talk,
  } = useSearch({
    from: '/dev/table',
  })
  // The fold is set before the table lays itself out, so its first frame is the one asked for.
  useState(() => {
    if (side !== undefined) setSideFolded(side === 'folded')
    return side
  })
  const real = useRealIds(cards === 'real', seats, hand, states === true)
  const game = useMemo(() => {
    // The state cards compare with printed numbers that come from the fixture, unless real cards bring their own.
    if (states === true) setDetailFetcher(cards === 'real' ? (id) => cardsApi.get(id) : printedDetail)
    if (doing === true || holds === true) setDetailFetcher(doingDetail)
    // The Rooms scene answers for its own cards, so the doors are named without a server.
    if (prompt === 'priority-rooms') setDetailFetcher(roomDetail)
    return fixtureGame({
      states,
      equip,
      reveal,
      counters,
      pod,
      crowd,
      far,
      doing,
      holds,
      standing,
      names,
      seats,
      board,
      prompt: panel === 'top' ? 'look-top' : prompt,
      holding: menu === undefined && panel === undefined ? undefined : true,
      turn,
      step,
      hand,
      satchel,
      rules,
      boss,
      spirit,
      rework,
      bare,
      phased,
      alone,
      watch,
      hides,
      watched,
      previewMs: preview,
      stops: stops === undefined ? undefined : parseStopSpec(stops),
      fullControl: fc === 'next' ? 'NextWindow' : fc === 'held' ? 'Held' : undefined,
      away,
      teams,
      result,
      permanents,
      real,
    })
  }, [
    seats,
    board,
    prompt,
    menu,
    panel,
    turn,
    step,
    hand,
    satchel,
    rules,
    boss,
    spirit,
    rework,
    bare,
    phased,
    alone,
    watch,
    hides,
    watched,
    states,
    equip,
    reveal,
    counters,
    pod,
    crowd,
    far,
    doing,
    holds,
    standing,
    names,
    cards,
    preview,
    stops,
    fc,
    away,
    real,
    teams,
    result,
    permanents,
  ])
  const view = game.session.store.getState().view
  const candidates = useMemo(
    () => (menu === undefined || view === null ? undefined : menuCandidates(view, view.viewer, menu)),
    [menu, view],
  )
  useOpenDevMenu(candidates)
  const panelCards = useMemo(
    () => (panel !== 'card' || view === null ? undefined : menuCandidates(view, view.viewer, 'permanent')),
    [panel, view],
  )
  useOpenDevPanel(panel === 'top' ? 'look' : panel, panelCards)
  // Asking for an effect turns the layer on, even where it is off by default.
  const options = useMemo(
    () => ({
      mode,
      focus,
      effects: fx === undefined && newturn !== true && moments !== true ? undefined : true,
      effectsSlow: slow,
      // A screenshot of the dev table shows the tour only when it asks for it.
      tour: false,
      ...(side === 'log' ? { sideTab: 'log' as const } : {}),
    }),
    [mode, focus, fx, newturn, moments, slow, side],
  )
  useDevHelp(tour, lexicon)
  useDevTalk(game.session, talk)
  useEffect(() => {
    if (takeback !== true || view === null) return
    game.session.store.setState({
      takeBackOffer: { player: view.viewer, kind: 'Cast', name: 'Lightning Bolt', at: 0 },
      goBackOffer: { player: view.viewer, step: 'Main1', active: view.viewer, at: 0 },
    })
  }, [takeback, game, view])
  useEffect(() => {
    if (news === true && view !== null) game.session.store.setState({ since: devNews(view.objects) })
  }, [news, game, view])
  useEffect(() => {
    if (goback === undefined || view === null) return
    const seats = view.players.map((player) => player.seat)
    const next = seats[(seats.indexOf(view.viewer) + 1) % seats.length] ?? view.viewer
    const asker = goback === 'ask' ? next : view.viewer
    if (goback === 'offer') {
      game.session.store.setState({
        goBackOffer: { player: asker, step: 'Main1', active: asker, at: 0 },
      })
      return
    }
    game.session.store.setState({
      goBackRequest: {
        offer: { player: asker, step: 'Main1', active: asker, at: 0 },
        waiting: goback === 'ask' ? [view.viewer] : seats.filter((seat) => seat !== view.viewer),
        deadlineMs: 15_000,
        at: Date.now(),
      },
    })
  }, [goback, game, view])
  useEffect(() => {
    if (decks === undefined || view === null) return
    game.session.store.setState({
      deckLists: devDeckLists(view.players.length, view.viewer, decks),
      seenCards: devSeenCards(view.players.length),
    })
  }, [decks, game, view])
  // The result closes for a look at the final table, as on the game page.
  const [review, setReview] = useState(false)
  return (
    <GameContext value={game}>
      <TableOptionsContext value={options}>
        <CardsApiContext
          value={
            prompt === 'priority-rooms'
              ? roomsApi
              : moments === true
                ? revealApi
                : doing === true || holds === true
                  ? doingApi
                  : cardsApi
          }
        >
          {/* A boss fight reads its rules from the dev content, not a server. */}
          <DelveContentContext value={boss === undefined ? undefined : DEV_BOSS_CONTENT}>
            <p className="sr-only" data-fixture={FIXTURE_MARKER}>
              Development fixture with {seats} seats
            </p>
            {result === undefined || review ? <GameTable /> : <GameOver onReview={() => setReview(true)} />}
            <DevFxControls initial={fx} open={bar} />
            <DevTurnChange on={newturn === true} />
            <DevMoments on={moments === true} count={shown} />
            <DevScript on={script === 'layout'} />
          </DelveContentContext>
        </CardsApiContext>
      </TableOptionsContext>
    </GameContext>
  )
}
