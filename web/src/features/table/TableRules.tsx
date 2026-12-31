import { useWatched } from './watching/useWatched'
import { ScrollTextIcon } from 'lucide-react'
import { useMemo } from 'react'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { usePlay } from '@/features/game/gameContext'
import { describeRules } from '@/lib/houseRules'
import { cn } from '@/lib/utils'
import { hasStanding } from './standing'

/** The house rules of this game that differ from its format's own, in words. */
function useRuleWords(): string[] {
  const rules = usePlay((state) => state.view?.house_rules)
  const format = usePlay((state) => state.view?.format ?? 'normal')
  const seats = usePlay((state) => state.view?.players.length ?? 2)
  return useMemo(() => describeRules(rules, format, seats), [rules, format, seats])
}

/**
 * How many buttons what goes on puts into the top bar: one for what is in effect or the house rules, one for the eye of
 * who watches. On an upright phone the first takes the place of the help, whose entries go to the table menu, and the
 * second that of the reactions, which then stand over the chat.
 */
export function useBarExtras(): number {
  const rules = useRuleWords().length > 0
  const watched = useWatched()
  const standing = usePlay((state) => hasStanding(state.view))
  return Number(rules || standing) + Number(watched)
}

/** The house rules at the foot of the list of what is in effect, on a phone, whose bar has room for one of the two buttons. */
export function RulesInStanding() {
  const words = useRuleWords()
  if (words.length === 0) return null
  return (
    <section data-slot="standing-rules" className="grid gap-1 border-t pt-2 text-sm sm:hidden">
      <h3 className="font-semibold">House rules</h3>
      <ul aria-label="House rules of this game" className="grid gap-1 text-muted-foreground">
        {words.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
    </section>
  )
}

/**
 * The house rules of this game that differ from its format's own, in the top bar: a button with the count that opens
 * the list, without its words in a narrow bar. Nothing is shown when the game plays by its format's rules, nor on a phone while the list of what is in
 * effect has a button (`TableStanding`), which tells them there.
 */
export function TableRules() {
  const words = useRuleWords()
  const standing = usePlay((state) => hasStanding(state.view))
  if (words.length === 0) return null
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            data-slot="table-rules"
            variant="ghost"
            size="sm"
            className={cn('shrink-0 max-sm:w-11 max-sm:gap-0.5 max-sm:px-0', standing && 'max-sm:hidden')}
            aria-label={`House rules: ${words.length} ${words.length === 1 ? 'differs' : 'differ'} from the format`}
          />
        }
      >
        <ScrollTextIcon aria-hidden="true" />
        <span aria-hidden="true" className="max-sm:sr-only @max-[72rem]/bar:sr-only">
          House rules
        </span>
        <span aria-hidden="true" className="rounded bg-foreground/15 px-1 text-xs leading-4">
          {words.length}
        </span>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-auto max-w-[calc(100vw-1rem)] gap-2 p-3">
        <PopoverTitle className="text-sm font-semibold">House rules</PopoverTitle>
        <ul aria-label="House rules of this game" className="grid gap-1 text-sm">
          {words.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      </PopoverContent>
    </Popover>
  )
}
