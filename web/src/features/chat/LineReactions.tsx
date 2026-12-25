import { SmilePlusIcon } from 'lucide-react'
import { useState } from 'react'
import { useGame, usePlay } from '@/features/game/gameContext'
import { mySeat } from '@/play/store'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { cn } from '@/lib/utils'
import { sameWho, selfWho } from '@/play/talk'
import { hearsPerson, setMuted, useTalkPrefs } from '@/play/talkPrefs'
import type { ChatReaction, ChatWho } from '@/protocol/generated'
import { EMOJI } from './emojiPart'
import { ReactionRow } from './ReactionRow'

/** How many names a reaction says before "and N more". */
const NAMES = 12

/** Who reacted, for the title and for a reader: "You, Bo and Mira". */
export function reactorNames(reaction: ChatReaction, me: ChatWho | null): string {
  const names = reaction.by.map((person) =>
    me !== null && sameWho(person.who, me) ? 'You' : person.name || 'Somebody',
  )
  const shown = names.length > NAMES ? [...names.slice(0, NAMES), `${names.length - NAMES} more`] : names
  const last = shown.at(-1) ?? ''
  return shown.length < 2 ? last : `${shown.slice(0, -1).join(', ')} and ${last}`
}

/** The reactions of line `line`, each a button that joins it or takes one's own away. Nothing while there are none. */
export function LineReactions({ line }: { line: number }) {
  const { session } = useGame()
  const everyone = usePlay((state) => state.chatReactions.get(line))
  const prefs = useTalkPrefs()
  const seat = usePlay(mySeat)
  const watcher = usePlay((state) => state.chatSelf)
  if (everyone === undefined) return null
  const me = selfWho({ seat, watcher })
  const reactions = everyone
    .map(({ emoji, by }) => ({
      emoji,
      by: by.filter((person) => (me !== null && sameWho(person.who, me)) || hearsPerson(prefs, person)),
    }))
    .filter(({ by }) => by.length > 0)
  if (reactions.length === 0) return null
  return (
    <span data-slot="line-reactions" className="mt-0.5 flex flex-wrap gap-1 pointer-coarse:gap-2">
      {reactions.map((reaction) => {
        const mine = me !== null && reaction.by.some((person) => sameWho(person.who, me))
        const names = reactorNames(reaction, me)
        return (
          <button
            key={reaction.emoji}
            type="button"
            aria-pressed={mine}
            aria-label={`${reaction.emoji} ${reaction.by.length}, ${names}`}
            title={names}
            onClick={() => session.reactToLine?.(line, reaction.emoji, !mine)}
            className={cn(
              // Under a finger the press area is 44 px high around a chip that keeps its size.
              'relative inline-flex h-6 min-w-10 items-center justify-center gap-1 rounded-full border px-1.5 text-xs tabular-nums outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:my-1 pointer-coarse:h-7 pointer-coarse:min-w-11 pointer-coarse:after:absolute pointer-coarse:after:-inset-y-2 pointer-coarse:after:inset-x-0',
              mine ? 'border-primary bg-primary/15' : 'border-border',
            )}
          >
            <span aria-hidden="true" className="text-sm leading-none">
              {reaction.emoji}
            </span>
            {reaction.by.length}
          </button>
        )
      })}
    </span>
  )
}

/** The button at the end of a line that opens the set, every emoji behind "More", and the mute of who said the line (`mutes`). */
export function AddReaction({ line, who, mutes }: { line: number; who: string; mutes?: string | undefined }) {
  const { session } = useGame()
  const [open, setOpen] = useState(false)
  const [all, setAll] = useState(false)
  const pick = (emoji: string): void => {
    session.reactToLine?.(line, emoji, true)
    setOpen(false)
  }
  if (session.reactToLine === undefined) return null
  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        setAll(false)
      }}
    >
      <PopoverTrigger
        aria-label={`React to ${who}`}
        className="float-right ml-1 flex size-6 items-center justify-center rounded-md text-muted-foreground opacity-0 outline-primary group-hover/line:opacity-100 hover:bg-muted hover:text-foreground focus-visible:opacity-100 focus-visible:outline-2 data-popup-open:opacity-100 pointer-coarse:relative pointer-coarse:opacity-60 pointer-coarse:after:absolute pointer-coarse:after:-inset-2.5"
      >
        <SmilePlusIcon aria-hidden="true" className="size-4" />
      </PopoverTrigger>
      <PopoverContent side="top" aria-label="Reactions" className="w-auto gap-1 p-1">
        {all ? (
          <EMOJI.Part symbols={false} onPick={pick} className="w-72 border-0 p-0" />
        ) : (
          <>
            <ReactionRow onPick={pick} />
            <button
              type="button"
              onClick={() => setAll(true)}
              className="h-8 rounded-md text-sm text-muted-foreground outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:h-11"
            >
              More emoji
            </button>
            {mutes === undefined ? null : (
              <button
                type="button"
                title={`Hide what ${mutes} says; "Chat settings" takes it back`}
                onClick={() => setMuted(mutes, true)}
                className="h-8 truncate rounded-md px-2 text-sm text-muted-foreground outline-primary hover:bg-muted focus-visible:outline-2 pointer-coarse:h-11"
              >
                Mute {mutes}
              </button>
            )}
          </>
        )}
      </PopoverContent>
    </Popover>
  )
}
