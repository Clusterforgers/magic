import { useCallback, useEffect, useState } from 'react'
import { loadInvites } from '@/lib/invites'
import type { Invite } from '@/lib/invites'
import type { Api, SeatCredential } from '@/net/api'

/** What the host may hand out, and how far the page is with it. */
export interface HostInvites {
  /** `asking` until the server answered, `failed` when it did not. */
  state: 'asking' | 'known' | 'failed'
  /** The join code; null when nobody joins by one, or not known (see `state`). */
  code: string | null
  /** The seats made with a link of their own, with their tokens. */
  seats: readonly Invite[]
  /** Asks again after a failure. */
  retry(): void
}

interface Asked {
  api: Pick<Api, 'hostInvites'>
  game: string
  credential: SeatCredential
  /** Only the host is asked for: the server refuses everybody else. */
  host: boolean
}

type Answer = Pick<HostInvites, 'state' | 'code' | 'seats'>

const ASKING: Answer = { state: 'asking', code: null, seats: [] }

/**
 * The join code and the seat links of the host's game. The tab that made the game holds them (`lib/invites`); any other
 * tab or device asks the server, which gives them to the host's seat or account alone.
 */
export function useHostInvites({ api, game, credential, host }: Asked): HostInvites {
  // Read once: `sessionStorage` may be blocked, and what it holds cannot change while the lobby is open.
  const [stored] = useState<Answer | null>(() => {
    const kept = loadInvites(game)
    return kept === null ? null : { state: 'known', code: kept.code ?? null, seats: kept.seats }
  })
  const [answer, setAnswer] = useState<Answer>(ASKING)
  const [asked, setAsked] = useState(0)
  const { token } = credential
  const asks = host && stored === null

  useEffect(() => {
    if (!asks) return
    let stale = false
    api.hostInvites(game, token === undefined ? {} : { token }).then(
      ({ code, seats }) => {
        if (!stale) setAnswer({ state: 'known', code, seats })
      },
      () => {
        if (!stale) setAnswer({ ...ASKING, state: 'failed' })
      },
    )
    return () => {
      stale = true
    }
  }, [asks, api, game, token, asked])

  const retry = useCallback(() => {
    setAnswer(ASKING)
    setAsked((count) => count + 1)
  }, [])
  return { ...(stored ?? answer), retry }
}
