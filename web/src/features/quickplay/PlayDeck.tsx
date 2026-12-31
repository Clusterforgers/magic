import { ChevronDownIcon, PlayIcon, RotateCcwIcon } from 'lucide-react'
import { memo } from 'react'
import type { ComponentProps } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { againstText, loadChoice } from './quickPlay'
import type { QuickChoice } from './quickPlay'

/** What `PlayDeck` takes. */
export interface PlayDeckProps {
  /** The deck's name, for the names of the two buttons. */
  name: string
  /** What the main button is called when not "Play <name>". */
  label?: string
  /** Whether the main button plays at once; else it opens the dialog, and the choice beside it is not needed. */
  atOnce: boolean
  /** This deck's game is being made. */
  starting: boolean
  onStart(from: HTMLElement): void
  /** Opens the dialog with the opponents. */
  onChoose(from: HTMLElement): void
  disabled?: boolean
  /** The id of what else describes the deck. */
  describedBy?: string
  /** What the wide main button reads when it plays a game again, not "Play <name>". */
  words?: string
  /** The opponents the main button plays; those of the last quick game when left out. */
  choice?: QuickChoice
  /** Writes the deck and the opponents out, for a page whose main button this is. */
  wide?: boolean
  size?: ComponentProps<typeof Button>['size']
  variant?: ComponentProps<typeof Button>['variant']
}

/** Play, which starts against the opponents of the last game, and a narrow button beside it that chooses others. */
export const PlayDeck = memo(function PlayDeck({
  name,
  label,
  atOnce,
  starting,
  onStart,
  onChoose,
  disabled = false,
  describedBy,
  words,
  choice,
  wide = false,
  size = wide ? 'lg' : 'sm',
  variant = wide ? 'default' : 'row',
}: PlayDeckProps) {
  const Icon = words === undefined ? PlayIcon : RotateCcwIcon
  const text = wide ? (words ?? `Play ${name}`) : 'Play'
  const chosen = atOnce ? (choice ?? loadChoice()) : null
  const against = chosen === null ? null : againstText(chosen)
  const hands = chosen?.freeHands === true ? ' New opening hands are free.' : ''
  return (
    <span
      data-slot="play-deck"
      className={cn('inline-flex', wide ? 'min-w-0 max-w-full max-sm:w-full' : 'shrink-0')}
    >
      <Button
        type="button"
        size={size}
        variant={variant}
        loading={starting}
        disabled={disabled}
        focusableWhenDisabled
        aria-haspopup={atOnce ? undefined : 'dialog'}
        aria-label={label ?? (wide ? undefined : `Play ${name}`)}
        aria-describedby={describedBy}
        title={against === null ? undefined : `Starts at once against: ${against}.${hands}`}
        className={cn(atOnce && 'rounded-r-none', wide && 'min-w-0 shrink px-4 max-sm:flex-1 sm:max-w-96')}
        onClick={(event) => onStart(event.currentTarget)}
      >
        {starting ? null : <Icon aria-hidden="true" />}
        {wide ? <span className="truncate">{text}</span> : text}
      </Button>
      {atOnce ? (
        <Button
          type="button"
          size={size}
          variant={variant}
          disabled={disabled || starting}
          focusableWhenDisabled
          aria-haspopup="dialog"
          aria-label={wide ? `${against}: choose another deck or opponents` : `Choose opponents for ${name}`}
          title={`Against: ${against}.${hands} Press to change.`}
          className={cn(
            '-ml-px rounded-l-none pointer-coarse:min-w-11',
            wide ? 'gap-1 px-3 text-sm' : 'px-2',
            variant === 'default' && 'border-l-on-primary/40',
          )}
          onClick={(event) => onChoose(event.currentTarget)}
        >
          {wide ? against : null}
          <ChevronDownIcon aria-hidden="true" />
        </Button>
      ) : null}
    </span>
  )
})
