import { useNavigate } from '@tanstack/react-router'
import { CircleAlertIcon, RotateCcwIcon } from 'lucide-react'
import { useState } from 'react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { useAuth, useAuthStore } from '@/features/auth/context'
import { fragmentOf, seatLinkPath } from '@/lib/seatLink'
import { api } from '@/net/api'
import { preconsApi } from '@/net/precons'
import { makeQuickGame, quickFailure } from './makeQuickGame'
import type { QuickPlayApis } from './makeQuickGame'
import type { QuickSetup } from './quickPlay'

/** One press for the same game again: the same deck, table size and bots, started at once. A refusal says why. */
export function PlayAgain({
  setup,
  apis = { games: api, precons: preconsApi },
}: {
  setup: QuickSetup
  apis?: Pick<QuickPlayApis, 'games' | 'precons'>
}) {
  const navigate = useNavigate()
  const auth = useAuthStore()
  const signedIn = useAuth((state) => state.status === 'signed-in')
  const [pending, setPending] = useState(false)
  const [failure, setFailure] = useState<string | null>(null)

  async function again(): Promise<void> {
    if (pending) return
    setPending(true)
    setFailure(null)
    try {
      const seat = await makeQuickGame(setup, apis)
      if (signedIn) void auth.getState().loadGames()
      await navigate({
        to: '/game/$gameId',
        params: { gameId: seat.game },
        hash: fragmentOf(seatLinkPath(seat.game, 0, seat.token)),
      })
    } catch (error) {
      setFailure(quickFailure(error, setup.deck))
    } finally {
      setPending(false)
    }
  }

  return (
    <>
      <Button
        size="lg"
        loading={pending}
        data-slot="play-again"
        className="col-span-2 sm:col-auto"
        onClick={() => void again()}
      >
        {pending ? null : <RotateCcwIcon aria-hidden="true" />}
        Play again
      </Button>
      {failure === null ? null : (
        <Alert variant="destructive" className="order-last col-span-2 basis-full">
          <CircleAlertIcon aria-hidden="true" />
          <AlertDescription className="text-foreground">{failure}</AlertDescription>
        </Alert>
      )}
    </>
  )
}
