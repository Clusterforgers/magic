/** The round since the viewer's last turn in the few words that stand until their first play: on a phone held upright in the dock's note, else in the strip, which holds nothing else then. */
import { useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { newsOf } from '@/play/sinceTurn'
import type { EventNames } from './eventText'
import { useParts } from './later'
import { useSeatNamer, useViewerSeat } from './names'
import type { RecapItem } from './recap'
import { sentenceCase, speak, voiced } from './speech'
import { SymbolText } from './SymbolText'
import { useIsReplay } from './tableOptions'

const NONE: readonly RecapItem[] = []

/**
 * What the others' turns held for the viewer, or for the player beside whom a spectator sits, and what now threatens
 * them; empty but from the start of their turn to their first play, over an empty stack.
 */
export function useRecap(): readonly RecapItem[] {
  const parts = useParts()
  const replay = useIsReplay()
  const name = useSeatNamer()
  const own = useViewerSeat()
  const side = usePlay((state) => state.watchSide)
  const viewer = own ?? side
  const open = usePlay(
    (state) => !replay && state.since?.open === true && (state.view?.stack.count ?? 0) === 0,
  )
  const since = usePlay((state) => (open ? state.since : null))
  const view = usePlay((state) => (open ? state.view : null))
  const objects = usePlay((state) => (open ? state.objectsById : null))
  return useMemo(() => {
    if (parts === null || since === null || view === null || objects === null || viewer === null) return NONE
    const names: EventNames = {
      seat: voiced(name, own),
      card: (id) => objects[id]?.name || 'a card',
      fall: (seat) => view.players.find((player) => player.seat === seat)?.fall,
    }
    const teams = view.house_rules?.teams
    const shared = teams?.mode === 'two_headed_giant' ? teams.seats : null
    const sharesLife = (seat: number): boolean =>
      seat === viewer || (shared !== null && shared[seat] === shared[viewer])
    return [
      ...parts.threatsOf(view, objects, names, viewer),
      ...parts.recapOf(since.round, names, { viewer, sharesLife, brief: true }),
      ...parts.newOf(view, objects, names, viewer, (object) => newsOf(since, object) === 'New'),
    ].map(({ kind, who, text }) => {
      // Spoken as one sentence, so that a verb after the viewer's own name agrees with it.
      const [first = '', ...rest] = speak(`${who}: ${text}`).split(': ')
      return { kind, who: sentenceCase(first), text: rest.join(': ') }
    })
  }, [parts, since, view, objects, viewer, own, name])
}

/** The items on one run of lines, each led by who or what did it. The log says the same, and a reader hears it there. */
export function RecapWords({ items, className }: { items: readonly RecapItem[]; className?: string }) {
  return (
    <p
      data-slot="recap"
      aria-hidden="true"
      title={items.map(({ who, text }) => `${who}: ${text}.`).join(' ')}
      className={cn('min-w-0 text-xs', className)}
    >
      {items.map(({ kind, who, text }, index) => (
        <span key={`${kind} ${who} ${index}`} data-kind={kind} className="text-muted-foreground">
          <span className={cn('font-semibold', kind === 'threat' ? 'text-destructive' : 'text-foreground')}>
            {who}:
          </span>{' '}
          <span className={kind === 'threat' || kind === 'you' ? 'text-foreground' : undefined}>
            <SymbolText text={text} />.
          </span>{' '}
        </span>
      ))}
    </p>
  )
}
