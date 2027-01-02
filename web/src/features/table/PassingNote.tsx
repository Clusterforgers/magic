import { usePlay } from '@/features/game/gameContext'
import { useSeatNamer } from './names'
import { passingText, usePassing } from './passingText'
import { useIsReplay } from './tableOptions'
import { waitingOn, waitingText } from './turnText'
import { useStable } from './useStable'

/**
 * Why nothing is asked, in a phone's dock beside the Stops button: that the seat is passed for and where, or, over a
 * spell or an ability, which takes the strip's room, whom the game waits for. For the eye alone: the strip's live line
 * says it to a screen reader. Its box is two lines high whatever it says, so the first line stays where it is while
 * priority goes round the table.
 */
export function PassingNote() {
  const passing = usePassing()
  const passed = usePlay(passingText)
  const replay = useIsReplay()
  const name = useSeatNamer()
  const waiting = usePlay(
    useStable((state) => (replay || (state.view?.stack.count ?? 0) === 0 ? null : waitingOn(state))),
  )
  const text = passing ? passed : waiting?.kind === 'others' ? waitingText(waiting, name) : ''
  if (text === '') return null
  return (
    <p
      data-slot="passing-note"
      aria-hidden="true"
      className="line-clamp-2 h-10 min-w-0 flex-[1_1_8rem] text-sm leading-5 font-medium"
    >
      {text}
    </p>
  )
}
