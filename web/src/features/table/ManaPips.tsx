import { cn } from '@/lib/utils'
import type { ManaType } from '@/protocol/generated'
import type { ManaPip } from './cardModel'
import { PIP, PIP_FROM, PIP_TO } from './cardSize'

interface ManaPipsProps {
  pips: readonly ManaPip[]
  /** Size classes for one symbol, such as `size-4 text-xs`. */
  sizeClass: string
  /** Names the group for a screen reader, such as "Mana cost". */
  label: string
  className?: string
}

/**
 * One symbol: a coloured disc with its letter or number. A hybrid symbol is a disc split on the diagonal, drawn without
 * letters (no room for two at the 12 px floor; the halves and the spoken name tell the colours), and a Phyrexian symbol
 * carries the phi mark.
 */
export function Pip({ pip, sizeClass }: { pip: ManaPip; sizeClass: string }) {
  const split = pip.split
  // The stroke between the costs of a split card's halves is no symbol of mana.
  if (pip.symbol === '/') {
    return (
      <span aria-hidden="true" data-pip="/" className={cn('inline-flex shrink-0 justify-center', sizeClass)}>
        /
      </span>
    )
  }
  return (
    <span
      aria-hidden="true"
      data-pip={pip.symbol}
      className={cn(
        'relative inline-flex shrink-0 items-center justify-center overflow-hidden rounded-full font-bold ring-1 ring-foreground/25',
        sizeClass,
        split === undefined
          ? PIP[pip.tone]
          : cn('bg-linear-to-br from-50% to-50%', PIP_FROM[pip.tone], PIP_TO[split]),
      )}
    >
      {split !== undefined && pip.text2 !== undefined ? null : (
        <span
          className={cn(
            split !== undefined &&
              'inline-flex size-[85%] items-center justify-center rounded-full bg-background/85 leading-none text-foreground',
          )}
        >
          {pip.text}
        </span>
      )}
    </span>
  )
}

/** The five colours as one disc, for "one mana of any colour"; decoration, so name it in words beside it. */
export function AnyPip({ sizeClass }: { sizeClass: string }) {
  return (
    <span
      aria-hidden="true"
      data-pip="any"
      style={{
        background:
          'conic-gradient(var(--color-mana-white) 0 20%, var(--color-mana-blue) 0 40%, var(--color-mana-black) 0 60%, var(--color-mana-red) 0 80%, var(--color-mana-green) 0 100%)',
      }}
      className={cn('inline-block shrink-0 rounded-full ring-1 ring-foreground/25', sizeClass)}
    />
  )
}

/** A row of mana symbols; the group has one spoken name and the symbols themselves are decoration. */
export function ManaPips({ pips, sizeClass, label, className }: ManaPipsProps) {
  const spoken = pips.map((pip) => pip.name).join(', ')
  return (
    <span role="img" aria-label={`${label}: ${spoken}`} className={cn('flex flex-wrap gap-0.5', className)}>
      {pips.map((pip) => (
        <Pip key={pip.key} pip={pip} sizeClass={sizeClass} />
      ))}
    </span>
  )
}

/** One disc with an even slice for each kind of mana; decoration, so say the kinds beside it. */
export function KindsDisc({ kinds, className }: { kinds: readonly ManaType[]; className?: string }) {
  const slice = 100 / Math.max(1, kinds.length)
  const stops = kinds.map(
    (kind, at) => `var(--mana-${kind.toLowerCase()}) ${at * slice}% ${(at + 1) * slice}%`,
  )
  return (
    <span
      aria-hidden="true"
      data-kinds={kinds.length}
      style={kinds.length === 0 ? undefined : { background: `conic-gradient(${stops.join(', ')})` }}
      className={cn('inline-block shrink-0 rounded-full ring-1 ring-foreground/25', className)}
    />
  )
}
