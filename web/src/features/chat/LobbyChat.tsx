import { ChevronUpIcon, MessageSquareIcon } from 'lucide-react'
import { useId, useRef, useState } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { mySeat } from '@/play/store'
import { useSeatNamer } from '@/features/table/names'
import { cn } from '@/lib/utils'
import { isOwnLine } from '@/play/talk'
import { heardLines, useTalkPrefs } from '@/play/talkPrefs'
import { gifWords } from './chatWords'
import { ChatBox } from './ChatBox'

/** The newest line in one row, or what the row is for while nobody has spoken. */
function LastLine() {
  const seat = usePlay(mySeat)
  const watcher = usePlay((state) => state.chatSelf)
  const prefs = useTalkPrefs()
  const last = usePlay((state) => heardLines(prefs, state.chat, { seat, watcher }).at(-1))
  const name = useSeatNamer()
  if (last === undefined) return <span className="text-muted-foreground">Say something to the table</span>
  const who = isOwnLine(last, { seat, watcher }) ? 'You' : last.by?.name || name(last.from)
  return (
    <span data-slot="chat-last">
      <span className="font-semibold">{who}</span>
      {last.table === true ? ' ' : ': '}
      <bdi>{last.gif === undefined ? last.text : gifWords(last.gif)}</bdi>
    </span>
  )
}

/**
 * The chat of a waiting room: one row with the newest line, in the bar that is always in the window. It opens the chat
 * over the page above it, so nothing moves when it opens, closes or gets a line.
 */
export function LobbyChat() {
  const [open, setOpen] = useState(false)
  const row = useRef<HTMLButtonElement>(null)
  const panel = useId()
  return (
    <section
      aria-label="Chat with the table"
      data-slot="lobby-chat"
      className="relative"
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || !open || event.defaultPrevented) return
        setOpen(false)
        row.current?.focus()
      }}
    >
      {open ? (
        <div
          id={panel}
          data-slot="lobby-chat-panel"
          className="surface absolute inset-x-0 bottom-full mb-2 h-[min(20rem,50dvh)] p-3 shadow-e3"
        >
          <ChatBox />
        </div>
      ) : null}
      <button
        ref={row}
        type="button"
        aria-expanded={open}
        aria-controls={open ? panel : undefined}
        onClick={() => setOpen(!open)}
        className="flex h-9 w-full min-w-0 items-center gap-2 rounded-md border px-3 text-left text-sm outline-primary focus-visible:outline-2 pointer-coarse:h-11"
      >
        <MessageSquareIcon aria-hidden="true" className="size-4 shrink-0" />
        <span className="sr-only">Chat </span>
        <span className="min-w-0 flex-1 truncate">{open ? 'Close the chat' : <LastLine />}</span>
        <ChevronUpIcon
          aria-hidden="true"
          className={cn('size-4 shrink-0 transition-transform duration-base', open && 'rotate-180')}
        />
      </button>
    </section>
  )
}
