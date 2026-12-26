import { Link } from '@tanstack/react-router'
import { EyeIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { buttonVariants } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { Api } from '@/net/api'
import { AGAIN_POLL_MS } from './useNextTable'
import { together } from './words'

/**
 * The next game of the table somebody watched, on their end screen: a line that waits for it and, once it runs, the way
 * to it. The room of the button is kept, so nothing moves when the game begins.
 */
export function WatchNext({
  api,
  game,
  players,
  onFound,
}: {
  api: Pick<Api, 'nextToWatch'>
  game: string
  /** What the people of the table are called. */
  players: readonly string[]
  /** Told once there is a game to watch. */
  onFound: () => void
}) {
  const [next, setNext] = useState<string | null>(null)
  useEffect(() => {
    let stale = false
    let asking = false
    const ask = (): void => {
      if (asking || document.visibilityState === 'hidden') return
      asking = true
      api
        .nextToWatch(game)
        .then((found) => {
          if (stale) return
          setNext(found)
          if (found !== null) onFound()
        })
        // The line keeps what it said; the next look may work.
        .catch(() => undefined)
        .finally(() => {
          asking = false
        })
    }
    ask()
    const timer = window.setInterval(ask, AGAIN_POLL_MS)
    document.addEventListener('visibilitychange', ask)
    return () => {
      stale = true
      window.clearInterval(timer)
      document.removeEventListener('visibilitychange', ask)
    }
  }, [api, game, onFound])
  const who = players.length === 0 ? 'the players' : together(players)
  return (
    <div data-slot="watch-next" className="flex h-11 w-full items-center gap-3">
      <p
        aria-live="polite"
        className={cn(
          'line-clamp-2 min-w-0 text-sm leading-tight wrap-anywhere sm:text-base sm:leading-tight',
          next === null ? 'text-muted-foreground' : 'font-medium',
        )}
      >
        {next === null
          ? `If ${who} ${players.length === 1 ? 'plays' : 'play'} again, you can watch from here.`
          : `${players.length === 0 ? 'The players' : who} ${players.length === 1 ? 'is' : 'are'} playing again.`}
      </p>
      {next === null ? null : (
        <Link
          to="/watch/$gameId"
          params={{ gameId: next }}
          className={cn(buttonVariants({ size: 'lg' }), 'shrink-0')}
        >
          <EyeIcon aria-hidden="true" />
          Watch
        </Link>
      )}
    </div>
  )
}
