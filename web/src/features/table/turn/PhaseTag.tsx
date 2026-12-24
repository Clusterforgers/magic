import { cn } from '@/lib/utils'
import type { Phase } from './phase'

/**
 * The phase's icon and name on its colour, the left end of the turn badge: the accent filled on the viewer's own turn,
 * the soft tint with an accent edge on another seat's. The colour is never the only sign, since the icon and the name
 * sit in it. `narrow`: left out on a phone. It repeats what the badge's words say about the step, so a screen reader skips it.
 */
export function PhaseTag({
  phase,
  yours,
  narrow = false,
}: {
  phase: Phase
  yours: boolean
  narrow?: boolean
}) {
  const Icon = phase.icon
  return (
    <span
      aria-hidden="true"
      data-slot="phase-tag"
      data-phase-id={phase.id}
      data-themed=""
      className={cn(
        'inline-flex h-7 shrink-0 items-center gap-1.5 rounded-l-full border-2 border-r-0 border-phase pr-2 pl-2.5 text-sm max-sm:pr-1 max-sm:pl-2 font-semibold whitespace-nowrap',
        yours ? 'bg-phase text-on-phase' : 'bg-phase-soft text-foreground',
        narrow && 'max-sm:hidden',
      )}
    >
      <Icon data-themed="" className={cn('size-4 shrink-0', yours ? 'text-on-phase' : 'text-phase')} />
      {/*
        A phone keeps the icon alone, so the badge's "Bo's turn · Round 5" is not cut; from 1024 px the step ladder beside the
        badge names the phase, so the badge says it once, in its words.
      */}
      <span data-slot="phase-name" className="max-sm:hidden lg:hidden">
        {phase.name}
      </span>
    </span>
  )
}
