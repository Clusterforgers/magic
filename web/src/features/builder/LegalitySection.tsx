import { LegalityWarning } from '@/features/decks/LegalityWarning'
import { Button } from '@/components/ui/button'
import type { Issue } from '@/protocol/generated'
import type { Draft } from './deckEdit'
import { mendsOf } from './mends'
import type { Mend } from './mends'
import { legalityLines } from './report'

interface LegalitySectionProps {
  /** `report.legality`: why the deck is not legal in its format. */
  issues: readonly Issue[]
  /** The format the report checked the deck in. */
  format: string
  /** The draft differs from the saved deck, so the issues are those of the saved one. */
  stale: boolean
  /** The deck on the screen, which the answers to an issue change; absent where the deck is not edited. */
  draft?: Draft
  /** Takes an answer to an issue. */
  onMend?: (mend: Mend) => void
}

/**
 * The ways the deck breaks the rules of its format, as a warning with plain sentences: the deck still goes to a game.
 * They are legality, not support, so they sit apart from the cards the game cannot play by itself. An issue with a
 * clear answer has it as a button beside it (`mends.ts`). Nothing is drawn for a legal deck.
 */
export function LegalitySection({ issues, format, stale, draft, onMend }: LegalitySectionProps) {
  if (issues.length === 0) return null
  return (
    <LegalityWarning
      slot="legality"
      format={format}
      issues={issues}
      lines={legalityLines(issues).map((line, index) => {
        const issue = issues[index]
        const mends = issue === undefined || draft === undefined ? [] : mendsOf(issue, draft)
        if (mends.length === 0) return line
        return {
          ...line,
          answers: mends.map((mend) => (
            <Button
              key={mend.label}
              type="button"
              variant="outline"
              size="sm"
              data-fix={issue?.code}
              className="h-auto min-h-7 max-w-full whitespace-normal pointer-coarse:min-h-11"
              onClick={() => onMend?.(mend)}
            >
              {mend.label}
            </Button>
          )),
        }
      })}
      aside={stale ? ' (as saved)' : null}
    />
  )
}
