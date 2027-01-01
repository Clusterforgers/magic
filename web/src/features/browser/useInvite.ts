/** What an invite link leads to, asked before the visitor is: who hosts, how full the game is, whether it runs. */
import { useEffect, useState } from 'react'
import type { Api } from '@/net/api'
import { LobbyError } from '@/net/lobbyErrors'
import type { LobbyGame } from '@/protocol/generated'

/** What is known of the game: `null` until the answer, or for good when the server could not say. */
export type Invite = { game: LobbyGame } | 'gone' | null

/**
 * Looks up the game `code` names, once; a null `code` asks nothing. A code no open game has is `gone`. Any other failure
 * leaves the page as it is without the answer: pressing Join says what is wrong.
 */
export function useInvite(api: Pick<Api, 'lookByCode'>, code: string | null): Invite {
  const [known, setKnown] = useState<{ code: string; invite: Invite } | null>(null)
  useEffect(() => {
    if (code === null) return
    let current = true
    api.lookByCode(code).then(
      (game) => {
        if (current) setKnown({ code, invite: { game } })
      },
      (error: unknown) => {
        if (current && error instanceof LobbyError && error.code === 'not_found') {
          setKnown({ code, invite: 'gone' })
        }
      },
    )
    return () => {
      current = false
    }
  }, [api, code])
  return known !== null && known.code === code ? known.invite : null
}
