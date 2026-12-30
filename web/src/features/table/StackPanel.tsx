import { usePlay } from '@/features/game/gameContext'
import { STACK_LIST, STACK_REST } from './later'
import { hasDetail } from './prompt/detail/asking'
import { DecisionDetail } from './prompt/detail/DecisionDetail'
import { ownDecision } from './prompt/ownDecision'
import { useDecisionHome } from './prompt/useDecisionHome'

/**
 * The stack, the next spell to resolve first and large with its targets, or a plain note when it is empty. Items of the
 * same make next to each other fold into their first with a count and a button that lists the rest. The list loads right
 * behind the table; the frame of a question comes with it, so no question waits for the list.
 */
export function StackPanel() {
  const deciding = usePlay((state) => hasDetail(ownDecision(state)))
  // A question at its card leaves the asking card here, so its lines are read against the card's words.
  const { base: home } = useDecisionHome()
  // Where the panel is the home the pending decision takes the tab: what asks, its question and answers, then the rest.
  if (deciding && home === 'panel') {
    return (
      <section
        aria-label="Stack"
        data-deciding=""
        className="@container grid content-start gap-2 rounded-xl bg-card p-3 ring-1 ring-foreground/10"
      >
        <DecisionDetail where="column">
          <STACK_REST.Part />
        </DecisionDetail>
      </section>
    )
  }
  return <STACK_LIST.Part />
}
