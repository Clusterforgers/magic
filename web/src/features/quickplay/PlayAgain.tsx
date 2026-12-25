import { CircleAlertIcon } from 'lucide-react'
import { useState } from 'react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { quickFailure, SHARED_APIS } from './makeQuickGame'
import type { QuickPlayApis } from './makeQuickGame'
import { PlayDeck } from './PlayDeck'
import type { QuickSetup } from './quickPlay'
import { useStartGame } from './useStartGame'

/**
 * One press for the same game again: the same deck, table size and bots, started at once, and beside it the way to
 * another deck or other opponents. A refusal says why.
 */
export function PlayAgain({
  setup,
  onChoose,
  apis = SHARED_APIS,
}: {
  setup: QuickSetup
  /** Opens the quick game dialog. */
  onChoose(from: HTMLElement): void
  apis?: Pick<QuickPlayApis, 'games' | 'precons'>
}) {
  const start = useStartGame(apis)
  const [pending, setPending] = useState(false)
  const [failure, setFailure] = useState<string | null>(null)

  async function again(): Promise<void> {
    if (pending) return
    setPending(true)
    setFailure(null)
    try {
      await start(setup)
    } catch (error) {
      setFailure(quickFailure(error, setup.deck))
    } finally {
      setPending(false)
    }
  }

  return (
    <>
      <PlayDeck
        wide
        atOnce
        name={setup.deck.name}
        words="Play again"
        choice={setup.choice}
        starting={pending}
        onStart={() => void again()}
        onChoose={onChoose}
      />
      {failure === null ? null : (
        <Alert variant="destructive" className="order-last basis-full">
          <CircleAlertIcon aria-hidden="true" />
          <AlertDescription className="text-foreground">{failure}</AlertDescription>
        </Alert>
      )}
    </>
  )
}
