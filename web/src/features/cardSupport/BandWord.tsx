import { cn } from '@/lib/utils'
import type { Band } from './bands'

/** A group's name behind a swatch of its fill, as the trend and the popularity table show it. */
export function BandWord({ band }: { band: Band }) {
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
      <span aria-hidden="true" className={cn('size-2.5 shrink-0 rounded-[3px]', band.fill)} />
      {band.word}
    </span>
  )
}
