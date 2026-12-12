import { Button } from '@/components/ui/button'
import { useOwnAdvice } from '../../consult'
import { CountedChoice } from '../CountedChoice'
import { usePrompt } from '../PromptContext'
import type { PromptComponent } from '../types'

/**
 * BottomCards: choose exactly `count` cards of your hand to put on the bottom of your library. A teammate's suggestion
 * (CR 805.3a) is said beside Confirm, and Use suggestion picks its cards.
 */
export const BottomCardsPrompt: PromptComponent<'BottomCards'> = ({ options }) => {
  const advice = useOwnAdvice()
  const { selection } = usePrompt()
  const extra =
    advice === null ? undefined : (
      <>
        <Button variant="outline" className="h-10 px-4" onClick={() => selection.set([...advice.cards])}>
          Use suggestion
        </Button>
        <p data-slot="consult-advice" role="status" className="min-w-0 text-sm font-medium">
          {advice.text}
        </p>
      </>
    )
  return (
    <CountedChoice
      offered={options.hand}
      count={options.count}
      what="put on the bottom of your library"
      answerWith={(chosen) => ({ BottomCards: chosen })}
      extra={extra}
    />
  )
}
