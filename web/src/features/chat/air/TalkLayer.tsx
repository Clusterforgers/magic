import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { useGame } from '@/features/game/gameContext'
import { seatHueStyle } from '@/features/table/PodParts'
import { useSide } from '@/features/table/sideContext'
import { useReducedMotion } from '@/hooks/useReducedMotion'
import { cn } from '@/lib/utils'
import { watches } from '@/play/talk'
import type { ChatLine } from '@/play/talk'
import { ChatText } from '../ChatText'
import { gifWords, watchMark } from '../chatWords'
import { REACTION_SET } from '../reactionSet'
import { hearsPerson, useTalkPrefs } from '@/play/talkPrefs'
import { wordRoom } from './measure'
import { BUBBLE_PX, EDGE_PX, LINE_PX } from './place'
import type { Room } from './place'
import { keyOf, ReactionAir } from './reactions'
import { speakerOf, useBubbles } from './useBubbles'
import type { Bubble } from './useBubbles'

/** The least width of a watcher's bubble in the top bar, in px. */
const BAR_LEAST_PX = 120

/** One bubble over its speaker's name, or on the reader's own pod on a phone (`wordRoom`). Nothing is drawn where there is no room: the count on the chat's button says it. */
function BubbleBox({ bubble, over, onOpen }: { bubble: Bubble; over: string; onOpen(): void }) {
  const { line, calls } = bubble
  const who = line.by?.who
  const letters =
    (line.by?.name.length ?? 0) + 2 + (line.gif === undefined ? line.text : gifWords(line.gif)).length
  const [room, setRoom] = useState<Room | null>(null)
  useLayoutEffect(() => {
    const table = document.querySelector('[data-region="bar"]')?.closest('section')
    if (table === null || table === undefined || who === undefined) return undefined
    const measure = (): void => setRoom(wordRoom(table, who, letters, BAR_LEAST_PX))
    measure()
    window.addEventListener('resize', measure)
    // A side column that folds or a pod that gets another shape changes the room without a new window.
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure)
    observer?.observe(table)
    // The turn's banner comes and goes in the bar, where watchers have their room.
    const bar = table.querySelector('[data-region="bar"]')
    const banner = new MutationObserver(measure)
    if (bar !== null && watches(who)) banner.observe(bar, { childList: true })
    return () => {
      banner.disconnect()
      window.removeEventListener('resize', measure)
      observer?.disconnect()
    }
    // `over` changes with what is open beside the table, which may lie on the name.
  }, [who, letters, over])
  if (room === null || line.by === undefined) return null
  const seat = who !== undefined && who !== 'Gone' && 'Seat' in who ? who.Seat : null
  const mark = watchMark(line.by)
  const words = (
    <span
      className={cn('min-w-0 [overflow-wrap:anywhere]', room.lines === 2 ? 'line-clamp-2' : 'line-clamp-1')}
    >
      <span className="font-semibold">{line.by.name}</span>
      {mark === null ? null : <span className="opacity-80"> ({mark})</span>}
      {': '}
      <ChatText text={line.gif === undefined ? line.text : gifWords(line.gif)} calls={line.calls} plain />
    </span>
  )
  const look = cn(
    'talk-bubble absolute flex max-w-80 items-center rounded-md border bg-popover px-1.5 text-left text-xs leading-4 text-popover-foreground shadow-e2',
    calls
      ? 'border-primary ring-1 ring-primary'
      : seat === null
        ? 'border-border'
        : 'border-[oklch(0.7_0.13_var(--seat-hue))]',
  )
  const style = {
    ...(seat === null ? {} : seatHueStyle(seat)),
    left: room.left,
    top: room.top,
    height: room.lines * LINE_PX + EDGE_PX,
    maxWidth: Math.min(room.width, BUBBLE_PX),
  }
  // A call stays until it is seen, so it can be pressed; any other bubble lets the press through to the name.
  return calls ? (
    <button
      type="button"
      data-slot="talk-bubble"
      data-of={who === undefined ? undefined : keyOf(who)}
      onClick={onOpen}
      className={cn(look, 'pointer-events-auto')}
      style={style}
    >
      {words}
    </button>
  ) : (
    <div
      data-slot="talk-bubble"
      data-of={who === undefined ? undefined : keyOf(who)}
      className={look}
      style={style}
    >
      {words}
    </div>
  )
}

/**
 * What the table hears without opening the chat: bubbles at their speakers and the reactions to the table. It lies over
 * everything, takes no room and lets every press through.
 */
export function TalkLayer() {
  const { session } = useGame()
  const side = useSide()
  const still = useReducedMotion()
  const prefs = useTalkPrefs()
  const layer = useRef<HTMLDivElement>(null)
  const said = useRef<HTMLParagraphElement>(null)
  const chatOpen = side.open && side.tab === 'chat'
  const hears = useCallback((line: ChatLine) => hearsPerson(prefs, line.by), [prefs])
  const bubbles = useBubbles(session.store, !chatOpen && prefs.bubbles, hears)

  useEffect(() => {
    const element = layer.current
    const listen = session.onTableReaction
    if (element === null || listen === undefined || !prefs.reactions) return undefined
    const table = document.querySelector('[data-region="bar"]')?.closest('section')
    if (table === null || table === undefined) return undefined
    const air = new ReactionAir(table, element, () => still)
    const stop = listen((reaction) => {
      if (!hearsPerson(prefs, reaction.by)) return
      air.show(reaction)
      const word = REACTION_SET.find((each) => each.emoji === reaction.emoji)?.word ?? reaction.emoji
      if (said.current !== null) said.current.textContent = `${reaction.by.name}: ${word}`
    })
    return () => {
      stop()
      air.clear()
    }
  }, [session, still, prefs])

  return createPortal(
    <div data-slot="talk-layer" className="pointer-events-none fixed inset-0 z-30 overflow-hidden">
      {/* No `role="status"`: that is the question's own line. */}
      <p ref={said} aria-live="polite" className="sr-only" />
      {bubbles.map((bubble) => (
        <BubbleBox
          key={speakerOf(bubble.line)}
          bubble={bubble}
          over={`${side.kind} ${side.open}`}
          onOpen={() => side.activate('chat')}
        />
      ))}
      {/* Over the bubbles, so a reaction beside a long one is seen. */}
      <div ref={layer} aria-hidden="true" />
    </div>,
    document.body,
  )
}
