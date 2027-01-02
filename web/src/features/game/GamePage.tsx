import { useMediaQuery } from '@/hooks/useMediaQuery'
import { cn } from '@/lib/utils'
import { useEffect, useMemo, useState } from 'react'
import type { ReactElement } from 'react'
import { useStore } from 'zustand'
import { useShallow } from 'zustand/react/shallow'
import { PageShell } from '@/components/PageShell'
import { usePageTitle } from '@/hooks/usePageTitle'
import { loadInvites } from '@/lib/invites'
import { forgetSeat, keepSeat } from '@/lib/keptSeats'
import type { SeatLink } from '@/lib/seatLink'
import { api as sharedApi } from '@/net/api'
import type { Api } from '@/net/api'
import { decksApi as sharedDecks } from '@/net/decks'
import { preconsApi as sharedPrecons } from '@/net/precons'
import type { PreconsApi } from '@/net/precons'
import type { DecksApi } from '@/net/decks'
import { REMOVED_TEXT } from '@/net/socket'
import { browserTimers } from '@/net/timers'
import { watchHeld } from '@/features/again/playedDeck'
import { useAuth } from '@/features/auth/context'
import { createSession } from '@/play/session'
import type { Session, SessionDeps } from '@/play/session'
import type { PlayState } from '@/play/store'
import { tutorialOf } from '@/features/learn/tutorials'
import { isLessonId } from '@/features/learn/course'
import { lessonSession } from '@/features/learn/lessonSession'
import type { LessonSession } from '@/features/learn/lessonSession'
import { useDeckPrefetch } from '@/features/cards/useDeckPrefetch'
import { whenIdle } from '@/features/cards/prefetch'
import type { PictureCard } from '@/protocol/generated'
import { delvesApi as sharedDelves } from '@/net/delves'
import type { DelvesApi } from '@/net/delves'
import { useReady } from '@/features/table/lazyPart'
import type { LazyPart } from '@/features/table/lazyPart'
import { TableOptionsContext } from '@/features/table/tableOptions'
import { connectionOf } from './connection'
import { ConnectionNotice } from './ConnectionNotice'
import { GameContext } from './gameContext'
import { LookBack } from './LookBack'
import { ReviewBar } from './ReviewBar'
import { SeatLinkMissing } from './SeatLinkMissing'
import { FIGHT_END, FIGHT_LOBBY, GAME_OVER, LESSON, LOBBY, TABLE } from './screens'
import { ServerNotice } from './ServerNotice'
import { WorkingNotice } from './WorkingNotice'
import { named, useGameInfo } from './useGameInfo'
import { useCallNotice } from '@/features/chat/useCallNotice'
import { useTurnTitle } from './useTurnTitle'

/** A window where the pods begin right under the table's bar: a phone upright or on its side. */
const PHONE = '(max-width: 639px), (max-height: 560px)'

/** The table options of a tutorial game: its coach, not the table tour, greets the player. */
const TUTORIAL_TABLE = { tour: false }
// No pictures to load ahead once the game is over; one constant, so the store's selector stays stable.
const NO_PICTURES: PictureCard[] = []

/** The parts of `SessionDeps` a caller may replace, such as the socket and the clock in tests. */
export type SessionOverrides = Omit<SessionDeps, 'game' | 'token' | 'name'>

/** Props of `GamePage`. */
export interface GamePageProps {
  /** The game's id, from the route. */
  gameId: string
  /** The seat and token from the address fragment, or null when there was none or it could not be read. */
  link: SeatLink | null
  /**
   * The username of the signed-in account, used only when `link` is null: the page then joins through the session
   * cookie (`/ws/{game}`), which the server maps to the account's own seat. Null for a guest.
   */
  account?: string | null
  /** The page watches the game as a spectator, with no seat, through the session cookie (`/ws/{game}/watch`). */
  watch?: boolean
  api?: Api
  /** The signed-in account's deck calls, for the deck chooser of the lobby: the shared client unless a test brings its own. */
  decks?: DecksApi
  /** The precons for the deck chooser: the shared client unless a test brings its own. */
  precons?: Pick<PreconsApi, 'list' | 'get'>
  /** The Delves client a boss fight's waiting room reads its run with: the shared client unless a test brings its own. */
  delves?: DelvesApi
  /** Fakes for the socket, timers and origin; leave out in the app. */
  deps?: SessionOverrides
}

/** `/game/$gameId`: connects this seat and shows whichever screen the connection and the game call for. */
export function GamePage({
  gameId,
  link,
  account = null,
  watch,
  api = sharedApi,
  decks = sharedDecks,
  precons = sharedPrecons,
  delves = sharedDelves,
  deps,
}: GamePageProps) {
  // A new game, seat, token or account is a new session, so the key makes it a new component rather than a stale one.
  if (watch === true) {
    return (
      <SeatedGame
        key={`${gameId}/watch`}
        gameId={gameId}
        token={undefined}
        watch
        name="Spectator"
        api={api}
        decks={decks}
        precons={precons}
        delves={delves}
        deps={deps}
      />
    )
  }
  if (link !== null) {
    return (
      <SeatedGame
        key={`${gameId}/${link.seat}/${link.token}`}
        gameId={gameId}
        token={link.token}
        sat={link.seat}
        name={joinName(gameId, link.seat)}
        api={api}
        decks={decks}
        precons={precons}
        delves={delves}
        deps={deps}
      />
    )
  }
  if (account === null) return <SeatLinkMissing gameId={gameId} />
  return (
    <SeatedGame
      key={`${gameId}/account/${account}`}
      gameId={gameId}
      token={undefined}
      name={account}
      api={api}
      decks={decks}
      precons={precons}
      delves={delves}
      deps={deps}
    />
  )
}

interface SeatedGameProps {
  gameId: string
  /** The seat token, or undefined to join through the session cookie. */
  token: string | undefined
  /** The seat the token opens, which a guest's browser keeps. */
  sat?: number
  /** The name sent in `Join`. */
  name: string
  /** A spectator's session, through the session cookie. */
  watch?: boolean
  api: Api
  decks: DecksApi
  precons: Pick<PreconsApi, 'list' | 'get'>
  delves: DelvesApi
  deps: SessionOverrides | undefined
}

// Only what decides the screen, so the many store updates of a running game do not re-render this component.
const screenState = (state: PlayState) => ({
  status: state.status,
  attempt: state.attempt,
  seat: state.seat,
  phase: state.phase,
  result: state.result,
  notice: state.notice,
  working: state.working,
  waitingRoom: state.lobby !== null,
})

/** The name sent in `Join`: the one the host gave the seat when this tab made the game, else "Seat N". */
function joinName(gameId: string, seat: number): string {
  return loadInvites(gameId)?.seats.find((invite) => invite.seat === seat)?.name ?? `Seat ${seat + 1}`
}

/**
 * Keeps a guest's seat in this browser once the server let them in, and forgets it when the game is gone or the host
 * gave the seat away. Nobody is known to be a guest before the server has said who is signed in.
 */
function useKeptSeat(game: string, link: SeatLink | null, seated: boolean, gone: boolean): void {
  const guest = useAuth((state) => state.status !== 'loading' && state.status !== 'signed-in')
  const seat = link?.seat
  const token = link?.token
  useEffect(() => {
    if (gone) forgetSeat(game)
    else if (guest && seated && seat !== undefined && token !== undefined) {
      const code = loadInvites(game)?.code
      keepSeat({ game, seat, token, ...(code === undefined ? {} : { code }) })
    }
  }, [game, seat, token, guest, seated, gone])
}

/** Keeps `session` connected while the page is mounted. */
function useConnected(session: Session): void {
  useEffect(() => {
    let mounted = true
    // One microtask later, so StrictMode's mount, unmount, mount probe opens one socket and not a throwaway first.
    queueMicrotask(() => {
      if (mounted) session.connect()
    })
    return () => {
      mounted = false
      session.disconnect()
    }
  }, [session])
}

/** A screen's code, whatever it takes. */
type Screen = Pick<LazyPart<object>, 'load' | 'ready'>

/** Loads the table while the page connects and, once a screen stands and the page is idle, the `end` of the game. */
function useScreensAhead(standing: boolean, end: Screen, lesson: boolean): void {
  useEffect(() => {
    for (const screen of lesson ? [TABLE, LESSON] : [TABLE]) screen.load().catch(() => undefined)
  }, [lesson])
  useEffect(() => {
    if (!standing) return
    return whenIdle(() => void end.load().catch(() => undefined))
  }, [standing, end])
}

function SeatedGame({
  gameId,
  token,
  sat,
  watch = false,
  name,
  api,
  decks,
  precons,
  delves,
  deps,
}: SeatedGameProps) {
  const [tutorial] = useState(() => tutorialOf(gameId))
  // A lesson's game sends no saved preferences and runs behind the lesson's gate (`docs/tutorial.md`, Gate).
  const [lesson] = useState(() =>
    tutorial !== null && (isLessonId(tutorial) || tutorial === 'manual') && !watch ? tutorial : null,
  )
  const [session] = useState<Session | LessonSession>(() => {
    const plain = createSession({ ...deps, game: gameId, token, name, watch, savedPrefs: lesson === null })
    return lesson === null ? plain : lessonSession(plain)
  })
  useConnected(session)
  useEffect(() => (watch ? undefined : watchHeld(gameId, session.store)), [gameId, session, watch])
  useDeckPrefetch(
    useStore(session.store, (store) => (store.phase === 'over' ? NO_PICTURES : store.deckPictures)),
    useStore(session.store, (store) => store.phase === 'lobby' && store.lobby !== null),
  )
  const state = useStore(session.store, useShallow(screenState))
  const asked = useGameInfo(api, gameId, {
    poll: state.phase === 'lobby',
    timers: deps?.timers ?? browserTimers,
  })
  // The waiting room names who sits down at once. The game may begin before the next look does, so its last word stays.
  const roster = useStore(session.store, (store) => store.lobby?.seats)
  const [seated, setSeated] = useState(roster)
  if (roster !== undefined && roster !== seated) setSeated(roster)
  const lookup = useMemo(() => named(asked, seated ?? []), [asked, seated])
  const context = useMemo(() => ({ game: gameId, session, lookup }), [gameId, session, lookup])

  const connection = connectionOf(state)
  useKeptSeat(
    gameId,
    token === undefined || sat === undefined || tutorial !== null ? null : { seat: sat, token },
    state.seat !== null,
    lookup.missing || connection.kind === 'closed' || state.notice === REMOVED_TEXT,
  )
  const [review, setReview] = useState(false)
  const phone = useMediaQuery(PHONE, false)
  const over = state.phase === 'over' && state.result !== null
  const ended =
    connection.kind === 'replaced' || connection.kind === 'stopped' || connection.kind === 'closed'

  // The screen is the game itself: the result, or what the seat sees once welcomed. Without one (still connecting,
  // or the seat was lost), the connection notice is the whole page. Each screen loads apart (`screens.ts`); the notice
  // stays until its code is in.
  let screen: ReactElement | null = null
  let part: Screen | null = null
  let title = connection.kind === 'closed' ? 'Game closed' : ended ? 'Disconnected' : 'Connecting'
  // A Delves boss fight has its own waiting room, and its end stays on the final table under its result until the
  // player goes on to the run (`FightEnd`).
  const delve = lookup.game?.delve ?? null
  // A Welcome does not say whether the game runs: the waiting room's code is asked for once the roster or the lookup
  // says it does not, so a visit to a running table never loads it.
  const inLobby = state.waitingRoom || lookup.failed || lookup.missing || lookup.game?.started === false
  if (over && delve !== null && !watch) {
    part = FIGHT_END
    screen = <FIGHT_END.Part delve={delve} />
    title = 'Game over'
  } else if (over && lesson !== null) {
    // A lesson ends on its final table under the coach's last card.
    part = TABLE
    screen = <TABLE.Part />
    title = 'Game over'
  } else if (over) {
    // The result closes for a look at the final table and its log, and comes back from the bar under them.
    part = review ? TABLE : GAME_OVER
    screen = review ? (
      <LookBack bar={<ReviewBar api={api} onResult={() => setReview(false)} />}>
        <TABLE.Part />
      </LookBack>
    ) : (
      <GAME_OVER.Part api={api} token={token} watch={watch} onReview={() => setReview(true)} />
    )
    title = 'Game over'
  } else if (state.seat !== null && !ended) {
    if (state.phase === 'playing') {
      part = TABLE
      screen = <TABLE.Part />
    } else if (delve !== null) {
      part = FIGHT_LOBBY
      screen = <FIGHT_LOBBY.Part delve={delve} client={delves} />
    } else {
      part = LOBBY
      screen = <LOBBY.Part api={api} decks={decks} precons={precons} token={token} />
    }
    title = state.phase === 'playing' ? 'Game' : 'Lobby'
  }
  const early = part === LOBBY && !inLobby
  const loaded = useReady(early ? null : part)
  if (early ? !LOBBY.ready() : !loaded) screen = null
  useScreensAhead(screen !== null, delve !== null && !watch ? FIGHT_END : GAME_OVER, lesson !== null)
  const called = useCallNotice(session.store, title)
  usePageTitle(useTurnTitle(session.store, called, screen !== null && state.phase === 'playing'))

  const retry = (): void => {
    session.disconnect()
    session.connect()
  }
  // Welcomed before the screen's code is in: still connecting, as far as the player can see.
  const shown: typeof connection =
    screen === null && (over || connection.kind === 'open') ? { kind: 'connecting' } : connection
  // The table is exactly the window, so a notice over it floats under its top bar instead of pushing it down.
  const floating = screen !== null && (state.phase === 'playing' || (over && review))
  const connectionNotice =
    shown.kind !== 'open' && (!over || screen === null) ? (
      <ConnectionNotice
        connection={shown}
        standalone={screen === null}
        missing={lookup.missing}
        via={token === undefined ? 'session' : 'link'}
        line={floating && phone}
        onRetry={retry}
      />
    ) : null
  const workingNotice =
    state.working !== null && state.status === 'open' && screen !== null && !over ? (
      <WorkingNotice stage={state.working} onDismiss={session.dismissWorking} />
    ) : null
  const serverNotice =
    state.notice !== null && screen !== null && !over ? (
      <ServerNotice message={state.notice} onDismiss={session.dismissNotice} />
    ) : null
  return (
    <GameContext value={context}>
      {floating ? (
        <div
          data-slot="table-notices"
          className="pointer-events-none fixed inset-x-0 top-11 z-50 mx-auto grid max-w-page gap-2 px-4 empty:hidden"
        >
          {connectionNotice === null ? null : (
            // A phone's pods begin right under the bar: there the notice takes the bar's own place.
            <div className={cn('pointer-events-auto', phone && 'fixed inset-x-0 top-0')}>
              {connectionNotice}
            </div>
          )}
          {workingNotice}
          {serverNotice === null ? null : <div className="pointer-events-auto">{serverNotice}</div>}
        </div>
      ) : (
        <>
          {connectionNotice === null ? null : (
            <PageShell className="pb-0 sm:pb-0">{connectionNotice}</PageShell>
          )}
          {workingNotice === null ? null : <PageShell className="pb-0 sm:pb-0">{workingNotice}</PageShell>}
          {serverNotice === null ? null : <PageShell className="pb-0 sm:pb-0">{serverNotice}</PageShell>}
        </>
      )}
      {tutorial === null ? (
        screen
      ) : (
        // A tutorial table runs its own coach, so the table tour does not start by itself over it.
        <TableOptionsContext value={TUTORIAL_TABLE}>{screen}</TableOptionsContext>
      )}
      {lesson !== null && 'coach' in session && screen !== null && (state.phase === 'playing' || over) ? (
        <LESSON.Part lesson={lesson} game={gameId} token={token} session={session} />
      ) : null}
    </GameContext>
  )
}
