import { ScrollTextIcon } from 'lucide-react'
import { describeRules, freeMulliganWords, gameFormat } from '@/lib/houseRules'
import type { HouseRules } from '@/protocol/generated'

interface LobbyRulesProps {
  rules: HouseRules | undefined
  /** The format key of the game. */
  format: string
  /** How many seats the table has. */
  seats: number
}

/** "House rules: Starting life 30 · 2 free mulligans": the rules that differ from the format's own; nothing when none do. */
export function LobbyRules({ rules, format, seats }: LobbyRulesProps) {
  const words = describeRules(rules, gameFormat(format), seats)
  if (words.length === 0) return null
  return (
    <p data-slot="lobby-rules" className="mt-2 flex items-start gap-2 text-sm text-muted-foreground">
      <ScrollTextIcon aria-hidden="true" className="mt-1 size-4 shrink-0" />
      <span className="[overflow-wrap:anywhere]">
        <span className="font-medium text-foreground">House rules:</span> {words.join(' · ')}
      </span>
    </p>
  )
}

interface LobbyMulligansProps extends Omit<LobbyRulesProps, 'seats'> {
  /** How many seats the table has; nothing is said before that is known. */
  seats: number | null | undefined
}

/** " · the first mulligan is free": what the number of seats gives, unless a house rule sets another number. */
export function LobbyMulligans({ rules, format, seats }: LobbyMulligansProps) {
  const words = seats ? freeMulliganWords(rules, format, seats) : null
  if (words === null) return null
  return (
    <span data-slot="lobby-mulligans" className="text-muted-foreground">
      {' · '}
      {words}
    </span>
  )
}
