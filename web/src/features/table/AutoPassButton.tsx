import { FastForward } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useGame, usePlay } from '@/features/game/gameContext'
import type { ObjectView } from '@/protocol/generated'
import { cn } from '@/lib/utils'
import { yieldKeyOf } from './StackYieldMenu'

/**
 * "Always pass this trigger" for an ability on the stack (its chip and its preview): the server passes for the seat at
 * once whenever an ability with the same name and words is on top, for the rest of the game; pressed again it takes the
 * yield back. Nothing for a spell, an unnamed ability, under Full Control (which asks anyway) or while offline. It
 * changes when the server says so.
 */
export function AutoPassButton({ object, compact = false }: { object: ObjectView; compact?: boolean }) {
  const { session } = useGame()
  const key = yieldKeyOf(object)
  const held = usePlay((state) =>
    key === null
      ? false
      : state.autoYields.some((other) => other.name === key.name && other.text === key.text),
  )
  const available = usePlay((state) => state.fullControl === 'Off' && state.status === 'open')
  if (key === null || !available) return null
  const label = held ? `Stop always passing ${object.name}` : `Always pass this trigger: ${object.name}`
  return (
    <Button
      type="button"
      data-slot="auto-pass"
      data-held={held || undefined}
      size="sm"
      variant={held ? 'default' : 'outline'}
      aria-pressed={held}
      aria-label={label}
      title={held ? 'Stop always passing this trigger' : 'Always pass this trigger for the rest of the game'}
      // Compact in the strip's one line: no taller than a stack chip.
      className={cn(
        !compact && 'w-fit gap-1.5 text-xs',
        // In the strip's one line: no taller than a stack chip, 44 px for a finger. A phone's strip has no room for a
        // word: there the card read large has the button.
        compact && 'relative hit-area h-7 gap-1 px-2 text-xs max-sm:hidden',
      )}
      onClick={(event) => {
        event.stopPropagation()
        if (held) session.clearAutoYield(key)
        else session.autoYield(object.id)
      }}
    >
      <FastForward aria-hidden="true" />
      {/* Where the strip is narrow the name of the top item needs the room more; the title and a reader keep the words. */}
      <span className={cn(compact && '@max-[56rem]/strip:sr-only')}>
        {held ? 'Always passing' : compact ? 'Always pass' : 'Always pass this trigger'}
      </span>
    </Button>
  )
}
