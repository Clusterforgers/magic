/** A small mark whose words show on hover and on a press, by mouse, finger or key: a chip of a pod, a crown. */
import type { ReactNode } from 'react'
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import { cn } from '@/lib/utils'
import { SymbolText } from './SymbolText'

/** A 44 px place for a finger around a small mark, which takes no room in its row. */
const FINGER =
  'pointer-coarse:relative pointer-coarse:after:absolute pointer-coarse:after:top-[calc(50%+var(--hit-shift,0px))] pointer-coarse:after:left-1/2 pointer-coarse:after:size-full pointer-coarse:after:min-h-11 pointer-coarse:after:min-w-11 pointer-coarse:after:-translate-1/2'

/**
 * `children` is what the mark draws, `words` the sentences that explain it, `title` the name over them, `slot` its
 * `data-slot`. `plain` draws the same inside a control that says the words itself, such as a tile.
 */
export function WordsMark({
  words,
  title,
  name = words.join(' '),
  slot,
  plain = false,
  className,
  data = {},
  children,
}: {
  words: readonly string[]
  title?: string | undefined
  /** What the mark is called aloud; all its words unless given. */
  name?: string | undefined
  slot: string
  plain?: boolean
  className?: string | undefined
  data?: Readonly<Record<`data-${string}`, string | undefined>>
  children: ReactNode
}) {
  if (plain)
    return (
      <span role="img" aria-label={name} title={name} data-slot={slot} {...data} className={className}>
        {children}
      </span>
    )
  return (
    <Popover>
      <PopoverTrigger
        openOnHover
        delay={250}
        aria-label={name}
        data-slot={slot}
        {...data}
        className={cn(className, FINGER, 'cursor-help')}
      >
        {children}
      </PopoverTrigger>
      <PopoverContent align="start" data-slot="mark-words" className="w-auto max-w-72 gap-1 p-2 text-sm">
        {title === undefined ? null : <PopoverTitle>{title}</PopoverTitle>}
        {words.map((line) => (
          <p key={line} className="leading-snug">
            <SymbolText text={line} />
          </p>
        ))}
      </PopoverContent>
    </Popover>
  )
}
