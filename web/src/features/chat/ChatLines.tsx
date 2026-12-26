import { memo, useEffect, useLayoutEffect, useMemo, useRef } from 'react'
import { useGame, usePlay } from '@/features/game/gameContext'
import { mySeat } from '@/play/store'
import { SEAT_LIFE, seatHueStyle } from '@/features/table/PodParts'
import { useSeatNamer } from '@/features/table/names'
import { useTabHidden } from '@/hooks/useTabHidden'
import { cn } from '@/lib/utils'
import { callsSelf, isOwnLine, watches } from '@/play/talk'
import type { ChatLine } from '@/play/talk'
import { heardLines, useTalkPrefs } from '@/play/talkPrefs'
import { ChatText } from './ChatText'
import { GifView } from './gif/GifView'
import { AddReaction, LineReactions } from './LineReactions'
import { watchMark } from './chatWords'

/** How far above its end, in px, the list still counts as read to the end, so a new line scrolls into sight. */
const NEAR_END_PX = 48

/** A speaker's name: a player's in the colour of their seat, a watcher's with the mark that they watch. */
function Speaker({ line, name, own }: { line: ChatLine; name: string; own: boolean }) {
  const mark = watchMark(line.by)
  const seated = line.by === undefined || !watches(line.by.who)
  return (
    <>
      <span
        data-slot="speaker"
        className={cn('font-semibold', seated && SEAT_LIFE)}
        style={seated ? seatHueStyle(line.from) : undefined}
      >
        {own ? 'You' : name}
      </span>
      {mark === null ? null : (
        <span data-slot="watching-mark" className="text-xs text-muted-foreground">
          {' '}
          ({mark})
        </span>
      )}
    </>
  )
}

/** One line of the chat: who said it and what. */
const Line = memo(function Line({
  line,
  name,
  own,
  called,
}: {
  line: ChatLine
  name: string
  own: boolean
  called: boolean
}) {
  if (line.table === true)
    return (
      <li data-slot="table-line" className="px-1 break-words text-muted-foreground italic">
        {own ? 'You' : name} {line.text}
      </li>
    )
  return (
    <li
      data-slot="chat-line"
      data-calls-you={called || undefined}
      className={cn(
        'group/line border-l-2 px-1.5 [overflow-wrap:anywhere]',
        called ? 'rounded-r-sm border-primary bg-primary/15' : 'border-transparent',
      )}
    >
      {line.line === undefined ? null : (
        <AddReaction
          line={line.line}
          who={own ? 'your line' : name}
          mutes={own ? undefined : line.by?.name || undefined}
        />
      )}
      <Speaker line={line} name={name} own={own} />:{' '}
      <bdi>
        {line.gif === undefined ? (
          <ChatText text={line.text} calls={line.calls} />
        ) : (
          <GifView gif={line.gif} />
        )}
      </bdi>
      {line.line === undefined ? null : <LineReactions line={line.line} />}
    </li>
  )
})

/** What was said so far, the newest line last and in sight unless the reader scrolled back. */
export function ChatLines({ className }: { className?: string }) {
  const { session } = useGame()
  const everything = usePlay((state) => state.chat)
  const seat = usePlay(mySeat)
  const watcher = usePlay((state) => state.chatSelf)
  const prefs = useTalkPrefs()
  const chat = useMemo(
    () => heardLines(prefs, everything, { seat, watcher }),
    [prefs, everything, seat, watcher],
  )
  const name = useSeatNamer()
  const scroller = useRef<HTMLDivElement>(null)
  // Whether the end was in sight before this change: a reader who scrolled back is left where they are.
  const following = useRef(true)
  const last = chat.at(-1)
  const said = last !== undefined && isOwnLine(last, { seat, watcher })
  useLayoutEffect(() => {
    const element = scroller.current
    if (element !== null && (following.current || said)) element.scrollTop = element.scrollHeight
  }, [last, said])
  const called = usePlay((state) => state.chatCalled !== null)
  const hidden = useTabHidden()
  useEffect(() => {
    if (called && !hidden) session.store.setState({ chatCalled: null })
  }, [called, hidden, session])
  // The keyboard of a phone and a panel that grows change the height, not the lines.
  useLayoutEffect(() => {
    const element = scroller.current
    if (element === null || typeof ResizeObserver === 'undefined') return undefined
    const observer = new ResizeObserver(() => {
      if (following.current) element.scrollTop = element.scrollHeight
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  return (
    <div
      ref={scroller}
      role="log"
      aria-label="Chat"
      aria-live="polite"
      tabIndex={0}
      onScroll={(event) => {
        const { scrollTop, scrollHeight, clientHeight } = event.currentTarget
        following.current = scrollHeight - scrollTop - clientHeight <= NEAR_END_PX
      }}
      className={cn(
        'min-h-16 flex-1 pointer-coarse:min-h-0 overflow-y-auto overscroll-contain rounded-md px-1 text-sm outline-primary focus-visible:outline-2',
        className,
      )}
    >
      {chat.length === 0 ? (
        <p className="p-2 text-muted-foreground">No messages yet.</p>
      ) : (
        <ol className="grid gap-1">
          {chat.map((line, index) => (
            <Line
              key={line.line ?? `own-${index}`}
              line={line}
              name={line.by?.name || name(line.from)}
              own={isOwnLine(line, { seat, watcher })}
              called={callsSelf(line, { seat, watcher })}
            />
          ))}
        </ol>
      )}
    </div>
  )
}
