import { MessageSquareTextIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/features/auth/context'
import { useGame } from '@/features/game/gameContext'
import { useIsReplay } from '@/features/table/tableOptions'
import { openFeedback } from './store'

/** "Feedback" in the table's menu, with the game and its moment; nothing on a server without accounts. */
export function TableFeedback({ onOpen }: { onOpen: () => void }) {
  const offered = useAuth((state) => state.status === 'signed-in' || state.status === 'signed-out')
  const { game, session } = useGame()
  const replay = useIsReplay()
  if (!offered) return null
  return (
    <Button
      variant="outline"
      className="justify-start"
      onClick={() => {
        const { view } = session.store.getState()
        openFeedback({
          page: replay ? 'replay' : view?.spectator === true ? 'watching' : 'table',
          game,
          turn: view?.turn.number ?? null,
          round: view?.turn.round ?? null,
          step: view?.turn.step ?? null,
        })
        onOpen()
      }}
    >
      <MessageSquareTextIcon aria-hidden="true" />
      Feedback
    </Button>
  )
}
