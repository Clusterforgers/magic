import type { ReactNode } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { canSetStops } from '../selectors'
import { StepLadder } from '../turn/StepLadder'
import { AutoSkipToggle } from './AutoSkipToggle'
import { FullControlToggle } from './FullControlToggle'
import { StopLadder } from './StopLadder'

/**
 * The pace settings of a seat that is still in a running game, as the panel the dock's "Stops" button opens
 * (`StopsDock`): the stops (the side switch and Keep, and the step ladder when the top bar has no room for it), Full
 * Control with its menu, and the auto-pass group ("Auto-skip triggers" with its list, "Pass until my turn" and the
 * stack stops), each under a small heading and a line of its own.
 */
export function StopsBar() {
  const shown = usePlay(canSetStops)
  if (!shown) return null
  return (
    <section aria-label="Stops and Full Control" data-slot="stops-bar" className="grid min-w-0 divide-y">
      <Part title="Stops">
        <StopLadder />
        <StepLadder place="panel" />
      </Part>
      <Part title="Full Control">
        <FullControlToggle />
      </Part>
      <Part title="Auto-pass">
        <AutoSkipToggle />
      </Part>
    </section>
  )
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div data-slot="stops-part" className="grid min-w-0 gap-1.5 px-3 py-2.5">
      <p
        aria-hidden="true"
        className="text-xs font-semibold tracking-wider text-muted-foreground uppercase"
      >
        {title}
      </p>
      {children}
    </div>
  )
}
