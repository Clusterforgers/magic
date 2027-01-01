import { Link } from '@tanstack/react-router'
import { DoorOpenIcon, PlayIcon } from 'lucide-react'
import { useEffect } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { buttonVariants } from '@/components/ui/button'
import { AgainLink, useAgainOffer } from '@/features/again/AgainLink'
import type { AgainApi } from '@/features/again/useNextTable'
import { useAuth, useAuthStore } from '@/features/auth/context'
import { continueText } from '@/features/games/format'
import { openGames, rememberedOpenGames, SHOWN_OPEN_GAMES } from '@/features/games/openGames'
import { cn } from '@/lib/utils'
import { api as sharedApi } from '@/net/api'
import type { Api } from '@/net/api'
import { useKeptGames } from './useKeptGames'

const ROW = 'flex min-w-0 flex-1 gap-2 max-sm:basis-full max-sm:flex-col'

/**
 * "Continue": a link into the newest running games and lobbies the signed-in user holds a seat of, from the My games
 * listing (one request when the page opens), so a lobby left before everybody was ready is found again however full it
 * is; My games has the others and the errors. Until the listing answers, the links that stood here last keep their
 * place empty, so nothing below moves. The table of the game this tab just finished comes first, for a guest too
 * (`AgainLink`), then the games a guest of this browser has a seat in (`useKeptGames`). A user with no such game and a
 * listing that fails show nothing.
 */
export function ContinueGames({ api = sharedApi }: { api?: AgainApi & Pick<Api, 'getGame'> }) {
  const offer = useAgainOffer(api)
  const store = useAuthStore()
  const status = useAuth((state) => state.status)
  // Only a listing that has just answered counts: one still loading or failed may name a lobby that has since
  // closed (a Delves run or a tournament that ended), and a link back into it would open nothing.
  const open = useAuth(
    useShallow((state) => (state.games.status === 'ready' ? openGames(state.games.games) : [])),
  ).filter((game) => game.game !== offer?.next?.game)
  const kept = useKeptGames(api).filter(
    ({ game }) => game !== offer?.next?.game && !open.some((one) => one.game === game),
  )
  const waiting = useAuth(
    (state) =>
      state.status === 'loading' ||
      (state.status === 'signed-in' && (state.games.status === 'idle' || state.games.status === 'loading')),
  )
  useEffect(() => {
    if (status === 'signed-in') void store.getState().loadGames()
  }, [status, store])
  const again = offer === null ? null : <AgainLink offer={offer} />
  if (waiting) {
    const places = Math.min(rememberedOpenGames(), SHOWN_OPEN_GAMES)
    if (places === 0) return again === null ? null : <div className={ROW}>{again}</div>
    return (
      <div data-slot="continue-places" className={ROW}>
        {again}
        {Array.from({ length: places }, (_, place) => (
          <div key={place} aria-hidden="true" className="h-9 pointer-coarse:min-h-11" />
        ))}
      </div>
    )
  }
  const links = [
    ...open.slice(0, SHOWN_OPEN_GAMES).map((game) => ({ ...game, text: continueText(game) })),
    ...kept,
  ]
  if (links.length === 0 && again === null) return null
  const more = open.length - SHOWN_OPEN_GAMES
  return (
    <section aria-label="Your games" className={ROW}>
      {again}
      {links.map((game) => {
        const Icon = game.status === 'lobby' ? DoorOpenIcon : PlayIcon
        const { text } = game
        return (
          <Link
            key={game.game}
            to="/game/$gameId"
            params={{ gameId: game.game }}
            data-continue={game.status}
            title={text}
            className={cn(buttonVariants({ variant: 'row' }), 'min-w-0 shrink justify-start')}
          >
            <Icon aria-hidden="true" />
            <span className="truncate">{text}</span>
          </Link>
        )
      })}
      {more > 0 ? (
        <Link to="/games" className={cn(buttonVariants({ variant: 'ghost' }), 'max-sm:self-start')}>
          {`${more} more`} <span className="sr-only">of your games</span>
        </Link>
      ) : null}
    </section>
  )
}
