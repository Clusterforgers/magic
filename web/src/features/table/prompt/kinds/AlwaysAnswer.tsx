import { useMemo } from 'react'
import { Button } from '@/components/ui/button'
import { useGame, usePlay } from '@/features/game/gameContext'
import type { AutoYield, ObjectView } from '@/protocol/generated'
import { answerKeyOf } from '../../autoSkips'

/** Props of `AlwaysAnswer`. */
export interface AlwaysAnswerProps {
  /** The seat's own ability that asks. */
  ability: AutoYield
  /** Whether a yes cannot be given now. */
  noYes: boolean
  /** Answers the question on show, once the rule is kept. */
  onAlways: (yes: boolean) => void
}

/**
 * "Always Yes" and "Always No": the server keeps the rule for the rest of the game and answers the ability from then on.
 * It stands under the asking card, off the band: a rule for the rest of the game is no answer to press in passing.
 */
export function AlwaysAnswer({ ability, noYes, onAlways }: AlwaysAnswerProps) {
  const { session } = useGame()
  const always = (yes: boolean) => () => {
    session.autoSkip({ kind: 'Answer', ability, yes })
    onAlways(yes)
  }
  return (
    <div
      data-slot="always-answer"
      className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground"
    >
      <span>For the rest of the game:</span>
      <span className="flex gap-1.5">
        <Button
          size="sm"
          variant="outline"
          aria-label={`Always answer Yes for ${ability.name}`}
          disabled={noYes}
          onClick={always(true)}
        >
          Always Yes
        </Button>
        <Button
          size="sm"
          variant="outline"
          aria-label={`Always answer No for ${ability.name}`}
          onClick={always(false)}
        >
          Always No
        </Button>
      </span>
    </div>
  )
}

/** The key of this seat's own ability on top of the stack when it is what asks about `source`, else null. */
export function useOwnAbility(source: ObjectView['id']): AutoYield | null {
  const seat = usePlay((state) => state.seat)
  const top = usePlay((state) => {
    const id = state.view?.stack.cards?.at(-1)
    return id === undefined ? undefined : state.objectsById[id]
  })
  return useMemo(() => answerKeyOf(top, seat, source), [top, seat, source])
}
