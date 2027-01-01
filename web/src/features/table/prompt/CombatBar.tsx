import type { LucideIcon } from 'lucide-react'
import type { ComponentProps } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'

/** Props of `BarButton`: a `Button` with an icon and a short visible word. */
export interface BarButtonProps extends Omit<ComponentProps<typeof Button>, 'children' | 'size'> {
  /** Left out for a word no picture says ("Clear"): the word then stands in every home. */
  icon?: LucideIcon
  /** The accessible name and the tooltip: "Choose all attackers". */
  label: string
  /** The short word the eye reads beside the icon: "All"; hidden in a narrow home, where the icon stands for it. */
  word: string
  /** The button answers: it keeps its word everywhere and stands on the last line of a phone's bar. */
  keepWord?: boolean
}

/** A button of the combat bar: an icon and a short word, named in full for assistive technology and as a tooltip. */
export function BarButton({
  icon: Icon,
  label,
  word,
  keepWord = false,
  className,
  ...props
}: BarButtonProps) {
  return (
    <Button
      size="sm"
      aria-label={label}
      title={label}
      data-answers={keepWord ? (props.variant === 'outline' ? 'other' : 'main') : undefined}
      className={cn('gap-1.5 px-2.5', className)}
      {...props}
    >
      {Icon === undefined ? null : <Icon aria-hidden="true" className="size-4" />}
      <span aria-hidden="true" data-slot="bar-word" data-keep={keepWord || Icon === undefined || undefined}>
        {word}
      </span>
    </Button>
  )
}
