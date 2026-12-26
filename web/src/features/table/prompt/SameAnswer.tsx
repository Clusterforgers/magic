import { useRef } from 'react'
import type { KeyboardEvent } from 'react'
import { cn } from '@/lib/utils'
import { usePrompt } from './PromptContext'

/**
 * For how many of the equal triggers that wait together the answer stands: all of them, or one by one. It is one line
 * with every question that several equal triggers ask, and nothing with a question that stands alone.
 */
export function SameAnswer() {
  const { same } = usePrompt()
  const group = useRef<HTMLDivElement>(null)
  if (same === undefined) return null
  const choices = [
    { all: true, word: `All ${same.times} the same` },
    { all: false, word: 'One by one' },
  ]
  // The arrows go to the other choice, as in any radio group.
  const turn = (event: KeyboardEvent): void => {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(event.key)) return
    event.preventDefault()
    event.stopPropagation()
    same.choose(!same.all)
    group.current?.querySelector<HTMLButtonElement>('[aria-checked="false"]')?.focus()
  }
  return (
    <div
      ref={group}
      role="radiogroup"
      aria-label={`${same.times} equal triggers ask this`}
      data-slot="same-answer"
      className="flex w-fit max-w-full rounded-md border p-0.5"
      onKeyDown={turn}
    >
      {choices.map(({ all, word }) => (
        <button
          key={word}
          type="button"
          role="radio"
          aria-checked={same.all === all}
          tabIndex={same.all === all ? 0 : -1}
          className={cn(
            'relative h-7 rounded-sm px-2.5 text-xs font-medium whitespace-nowrap tabular-nums outline-offset-2 outline-primary focus-visible:outline-2 pointer-coarse:h-8 pointer-coarse:before:absolute pointer-coarse:before:inset-x-0 pointer-coarse:before:-inset-y-1.5',
            same.all === all
              ? 'bg-primary/20 text-foreground ring-1 ring-primary'
              : 'text-muted-foreground hover:text-foreground',
          )}
          onClick={() => same.choose(all)}
        >
          {word}
        </button>
      ))}
    </div>
  )
}
