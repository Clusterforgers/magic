import { Minus, Plus, Split } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { BarButton } from './CombatBar'

/** Props of `AttackShare`. */
export interface AttackShareProps {
  /** The name the equal creatures share. */
  name: string
  /** How many of them there are. */
  total: number
  /** What the count is about: the short name of the defender chosen now. */
  at: string
  /** How many of them attack it. */
  count: number
  /** No other one can be sent there. */
  full: boolean
  onLess: () => void
  onMore: () => void
  /** Shares all of them evenly among the players; left out with one player to attack. */
  onShare: (() => void) | undefined
}

/**
 * How many of a group of equal creatures attack the defender chosen now, with a step each way, and a button that shares
 * the whole group among the players.
 */
export function AttackShare({ name, total, at, count, full, onLess, onMore, onShare }: AttackShareProps) {
  const step = 'size-8 pointer-coarse:size-11'
  return (
    <>
      <div
        role="group"
        aria-label={`${name}: how many attack ${at}`}
        data-slot="attack-share"
        className="flex items-center gap-1"
      >
        <Button
          variant="outline"
          size="icon"
          className={step}
          aria-label={`One ${name} less at ${at}`}
          disabled={count === 0}
          onClick={onLess}
        >
          <Minus aria-hidden="true" />
        </Button>
        <span aria-live="polite" className="min-w-14 text-center text-sm whitespace-nowrap tabular-nums">
          <span className="font-semibold">{count}</span> of {total}
        </span>
        <Button
          variant="outline"
          size="icon"
          className={step}
          aria-label={`One ${name} more at ${at}`}
          disabled={full}
          onClick={onMore}
        >
          <Plus aria-hidden="true" />
        </Button>
      </div>
      {onShare === undefined ? null : (
        <BarButton
          variant="outline"
          icon={Split}
          label={`Split the ${total} evenly between the players`}
          word="Split evenly"
          onClick={onShare}
        />
      )}
    </>
  )
}
