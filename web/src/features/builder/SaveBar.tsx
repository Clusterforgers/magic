import { CircleAlertIcon, PencilIcon, SaveIcon } from 'lucide-react'
import { useId } from 'react'
import { anchor } from '@/features/learn/anchors'
import { Button } from '@/components/ui/button'
import { PlayDeck } from '@/features/quickplay/PlayDeck'
import { cn } from '@/lib/utils'
import type { SaveStatus } from './saveStatus'

interface SaveBarProps {
  status: SaveStatus
  onSave: () => void
  /** Saves what is unsaved and starts a game with the deck; absent for a deck with no cards. */
  onPlay?: (from: HTMLElement, choose: boolean) => void
  /** Whether Play starts without asking whom to play. */
  atOnce?: boolean
  /** The game is being made. */
  starting?: boolean
}

/**
 * The foot of the deck pane, always in the window: what saving would do or what stands in the way, Save and Play. The
 * one that comes next is the filled one: Save while there is something to save, else Play, which also saves first. Save
 * stays focusable when there is nothing to save (`aria-disabled`) and is described by the sentence beside it.
 */
export function SaveBar({ status, onSave, onPlay, atOnce = false, starting = false }: SaveBarProps) {
  const id = useId()
  const blocked = status.kind === 'blocked'
  return (
    <div
      data-slot="save-bar"
      {...anchor('builder.save')}
      data-status={status.kind}
      className="sticky bottom-0 z-10 flex items-center justify-between gap-3 rounded-b-[inherit] border-t bg-surface p-3"
    >
      <p
        id={id}
        className={cn(
          'flex min-w-0 items-start gap-2 text-sm',
          blocked ? 'text-destructive' : 'text-muted-foreground',
        )}
      >
        {blocked ? (
          <CircleAlertIcon aria-hidden="true" className="mt-1 size-4 shrink-0" />
        ) : status.kind === 'ready' ? (
          <PencilIcon aria-hidden="true" className="mt-1 size-4 shrink-0" />
        ) : null}
        <span>{status.text}</span>
      </p>
      <div className="flex shrink-0 items-center gap-2">
        <Button
          type="button"
          variant={status.kind === 'saved' ? 'outline' : 'default'}
          loading={status.kind === 'saving'}
          aria-disabled={status.kind === 'saved' || undefined}
          aria-describedby={id}
          onClick={() => status.kind !== 'saved' && onSave()}
        >
          <SaveIcon aria-hidden="true" />
          Save
        </Button>
        {onPlay === undefined ? null : (
          <PlayDeck
            name="this deck"
            label={status.kind === 'saved' ? 'Play this deck' : 'Save and play this deck'}
            size="default"
            variant={status.kind === 'saved' ? 'default' : 'row'}
            disabled={status.kind === 'blocked' || status.kind === 'saving'}
            atOnce={atOnce}
            starting={starting}
            onStart={(from) => onPlay(from, false)}
            onChoose={(from) => onPlay(from, true)}
          />
        )}
      </div>
    </div>
  )
}
