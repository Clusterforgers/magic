import { Settings2Icon, SmilePlusIcon } from 'lucide-react'
import { useState } from 'react'
import { cn } from '@/lib/utils'
import { useGame, usePlay } from '@/features/game/gameContext'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { lazyPart } from '@/features/table/lazyPart'
import { useBarExtras } from '@/features/table/TableRules'
import { REACTION_CELL, ReactionRow } from './ReactionRow'

/** The settings, whose code comes as the panel opens, one press before they show. */
const SETTINGS = lazyPart(() => import('./TalkSettings').then((module) => module.TalkMenu))

/** What a reaction made now is about, while something waits on the stack: its top by name. */
function About() {
  const spell = usePlay((state) => {
    const top = state.view?.stack.cards?.at(-1)
    return top === undefined ? null : state.objectsById[top]?.name || 'the stack'
  })
  return spell === null ? null : (
    <p data-slot="react-about" className="max-w-64 truncate px-2 pt-1 text-xs text-muted-foreground">
      React to {spell}
    </p>
  )
}

/**
 * The button of the top bar that shows the table an emoji for a moment. While something waits on the stack the
 * reaction is about its top, so the table sees what somebody laughs at. The settings of the talk are
 * behind it. A phone whose bar is full has it over the chat instead (`inChat`), in words.
 */
export function ReactButton({ compact = false, inChat = false }: { compact?: boolean; inChat?: boolean }) {
  const { session } = useGame()
  const [open, setOpen] = useState(false)
  const [settings, setSettings] = useState(false)
  const gifs = usePlay((state) => state.gifKey !== null)
  const full = useBarExtras() > 1
  const react = session.reactToTable
  if (react === undefined || (inChat && !full)) return null
  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        setSettings(false)
        if (next) SETTINGS.load().catch(() => undefined)
      }}
    >
      <PopoverTrigger
        render={
          <Button
            data-slot="react-button"
            variant={inChat ? 'outline' : 'ghost'}
            size={inChat ? 'sm' : compact ? 'icon-sm' : 'icon'}
            title="React"
            aria-label={inChat ? undefined : 'React'}
            className={
              inChat ? 'mb-2 w-full pointer-coarse:h-11 sm:hidden' : full ? 'max-sm:hidden' : undefined
            }
          />
        }
      >
        <SmilePlusIcon aria-hidden="true" />
        {inChat ? 'React at the table' : null}
      </PopoverTrigger>
      {/* It goes by fading alone, so the reactions stand still under the finger that pressed one. */}
      <PopoverContent
        aria-label="React"
        className={cn('gap-1 data-[ending-style]:transform-none', settings ? 'w-80 p-3' : 'w-auto p-1')}
      >
        {settings ? (
          <SETTINGS.Part offered={gifs} />
        ) : (
          <>
            <About />
            <ReactionRow
              onPick={(emoji) => {
                react(emoji, session.store.getState().view?.stack.cards?.at(-1))
                setOpen(false)
              }}
            >
              <button
                type="button"
                title="Chat settings"
                aria-label="Chat settings"
                onClick={() => setSettings(true)}
                className={cn(REACTION_CELL, 'text-muted-foreground')}
              >
                <Settings2Icon aria-hidden="true" className="size-4" />
              </button>
            </ReactionRow>
          </>
        )}
      </PopoverContent>
    </Popover>
  )
}
