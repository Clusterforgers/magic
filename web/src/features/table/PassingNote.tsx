import { usePlay } from '@/features/game/gameContext'
import { passingText, usePassing } from './passingText'

/**
 * Why the seat is passed for, in a phone's dock beside the Stops button that changes it: the strip has no room for it
 * and a spell. For the eye alone: the strip's live line says it to a screen reader.
 */
export function PassingNote() {
  const passing = usePassing()
  const text = usePlay(passingText)
  if (!passing) return null
  return (
    <p
      data-slot="passing-note"
      aria-hidden="true"
      className="line-clamp-2 min-w-0 flex-[1_1_8rem] text-sm leading-5 font-medium"
    >
      {text}
    </p>
  )
}
