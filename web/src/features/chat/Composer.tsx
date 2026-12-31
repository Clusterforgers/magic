import { SmileIcon } from 'lucide-react'
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { FormEvent, KeyboardEvent } from 'react'
import { useGame, usePlay } from '@/features/game/gameContext'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { SymbolText } from '@/features/table/SymbolText'
import { cn } from '@/lib/utils'
import { MAX_CHAT_CHARS } from '@/play/talk'
import type { ChatWho } from '@/protocol/generated'
import { refusalText } from './chatWords'
import { completed, findPeople, typingAt } from './completion'
import { CompletionList, completionId } from './CompletionList'
import type { Completion } from './CompletionList'
import { findEmoji, useEmoji, withEmoji } from './emoji'
import { EMOJI } from './emojiPart'
import { lazyPart } from '@/features/table/lazyPart'
import { hasCoarsePointer } from '@/features/table/useCoarsePointer'
import { useKeptProblem } from './gif/keptGifs'
import { PersonMark, personHint } from './PersonMark'
import { usePeople } from './usePeople'

/** The GIFs, whose code comes as the emoji panel opens, one press before they show, and the reader's own beside them. */
const GIFS = lazyPart(() => import('./gif/GifPicker').then((module) => module.GifPicker))
const OWN_GIFS = lazyPart(() => import('./gif/OwnGifRow').then((module) => module.OwnGifRow))

/** How long the reason of a refusal stays, in ms. */
export const REFUSAL_MS = 5000

/** The most entries a list offers. */
const MOST = 8

/** The words of a refusal for `REFUSAL_MS`, else null. */
function useRefusal(): string | null {
  const refused = usePlay((state) => state.chatRefused)
  const [closed, setClosed] = useState(refused)
  useEffect(() => {
    if (refused === null) return undefined
    const timer = setTimeout(() => setClosed(refused), REFUSAL_MS)
    return () => clearTimeout(timer)
  }, [refused])
  return refused === null || refused === closed ? null : refusalText(refused.reason)
}

/** Where one writes to the table: the one box for it, in the side panel, the lobby and on the watch page. */
export function Composer() {
  const { session } = useGame()
  const refused = usePlay((state) => state.chatRefused)
  const reason = useRefusal()
  const keptProblem = useKeptProblem()
  const [text, setText] = useState('')
  const [caret, setCaret] = useState(0)
  const [picking, setPicking] = useState(false)
  const [gifs, setGifs] = useState(false)
  const gifKey = usePlay((state) => state.gifKey)
  // The place of the word whose list was closed with Escape: it stays closed for that word.
  const [dismissed, setDismissed] = useState<number | null>(null)
  const [active, setActive] = useState(0)
  const sent = useRef('')
  // Whom the writer chose from the list, so the server can tell two of one name apart.
  const picked = useRef<ChatWho[]>([])
  const input = useRef<HTMLInputElement>(null)
  // Where the caret goes once the new text is drawn.
  const jump = useRef<number | null>(null)
  const inputId = useId()
  const listId = useId()

  // The server took the last line back: it returns to the box, unless something new is written there already.
  const [seen, setSeen] = useState(refused)
  if (refused !== seen) {
    setSeen(refused)
    if (refused !== null && text === '') setText(sent.current)
  }

  const typing = typingAt(text, caret)
  const book = useEmoji(typing !== null || picking || text.includes(':'))
  const people = usePeople()
  const listed = typing !== null && typing.start !== dismissed ? typing : null
  const found = listed?.kind === 'emoji' && book !== null ? findEmoji(book, listed.query, MOST) : []
  const named = listed?.kind === 'person' ? findPeople(people, listed.query, MOST) : []
  const rows: Completion[] = named.map((person) => ({
    key: JSON.stringify(person.who),
    mark: <PersonMark person={person} />,
    label: person.name,
    hint: personHint(person, named),
  }))
  for (const each of found)
    rows.push({
      key: each.text,
      mark: (
        <span aria-hidden="true" className="w-6 shrink-0 text-center text-lg">
          <SymbolText text={each.text} />
        </span>
      ),
      label: `:${each.names[0]}:`,
    })
  const open = rows.length > 0
  const at = Math.min(active, rows.length - 1)

  useLayoutEffect(() => {
    if (jump.current === null) return
    input.current?.setSelectionRange(jump.current, jump.current)
    jump.current = null
  })

  function write(next: string, to: number): void {
    // Units of UTF-16, as the box's own limit counts.
    if (next.length > MAX_CHAT_CHARS) return
    setText(next)
    setCaret(to)
    jump.current = to
  }

  function change(next: string, to: number): void {
    setActive(0)
    if (typingAt(next, to)?.start !== dismissed) setDismissed(null)
    // A name closed by its second colon becomes its emoji at once.
    const drawn = book !== null && next.charAt(to - 1) === ':' ? withEmoji(book, next.slice(0, to)) : null
    if (drawn !== null && drawn !== next.slice(0, to)) write(drawn + next.slice(to), drawn.length)
    else {
      setText(next)
      setCaret(to)
    }
  }

  function pick(index: number): void {
    if (typing === null) return
    const person = named[index]
    const put = person === undefined ? found[index]?.text : `@${person.name}`
    if (put === undefined) return
    if (person !== undefined) picked.current.push(person.who)
    const next = completed(text, caret, typing.start, put)
    write(next.text, next.caret)
    setActive(0)
  }

  function keyDown(event: KeyboardEvent<HTMLInputElement>): void {
    // The Enter that ends a word of an input method is not one to send with.
    if (event.nativeEvent.isComposing) return
    if (event.key === 'Escape' && (open || picking)) {
      // Closes the list alone, not the panel around the chat.
      event.preventDefault()
      event.stopPropagation()
      setPicking(false)
      if (typing !== null) setDismissed(typing.start)
      return
    }
    if (!open) return
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      setActive((at + (event.key === 'ArrowDown' ? 1 : rows.length - 1)) % rows.length)
    } else if ((event.key === 'Enter' && !event.shiftKey) || (event.key === 'Tab' && !event.shiftKey)) {
      event.preventDefault()
      pick(at)
    }
  }

  function send(event: FormEvent): void {
    event.preventDefault()
    const line = book === null ? text : withEmoji(book, text)
    if (line.trim() === '') return
    // Keep the text when it was not sent, so a dropped connection loses nothing.
    const calls = line.includes('@') ? picked.current : []
    if (!(calls.length === 0 ? session.chat(line) : session.chat(line, calls))) return
    picked.current = []
    sent.current = line
    setText('')
    setCaret(0)
    setPicking(false)
  }

  function closeGifs(): void {
    setPicking(false)
    if (!hasCoarsePointer()) input.current?.focus()
  }
  function gifSent(): void {
    // A GIF that is taken back leaves the box as it is.
    sent.current = ''
    closeGifs()
  }

  return (
    <div data-slot="composer" data-picking={picking || undefined} className="flex min-h-0 flex-col gap-2">
      {/* Between the lines and the box: the last lines stay in sight above it. */}
      {picking ? (
        <div
          className={cn(
            'flex min-h-0 flex-col gap-2 rounded-md border bg-popover p-2 text-popover-foreground',
            // A low window has no room for a row of GIFs over a list of its own: both scroll as one.
            !gifs &&
              '[@media(max-height:30rem)]:block [@media(max-height:30rem)]:overflow-y-auto [@media(max-height:30rem)]:p-1',
            gifs && gifKey !== null ? 'h-80' : 'h-64',
          )}
        >
          {gifKey === null || gifs ? null : (
            <div className="flex shrink-0 gap-1">
              <Button
                variant="outline"
                className="px-3 only:w-full pointer-coarse:h-11"
                onClick={() => setGifs(true)}
              >
                GIF
              </Button>
              <OWN_GIFS.Part onSent={gifSent} />
            </div>
          )}
          {gifs && gifKey !== null ? (
            <GIFS.Part onEmoji={() => setGifs(false)} onClose={closeGifs} onSent={gifSent} />
          ) : (
            <EMOJI.Part
              symbols
              onPick={(put) => write(text.slice(0, caret) + put + text.slice(caret), caret + put.length)}
              className="max-h-none flex-1 border-0 p-0 [@media(max-height:30rem)]:overflow-visible"
            />
          )}
        </div>
      ) : null}
      {/* On a phone the search for GIFs takes the place of the box, or the results have no room. */}
      <form
        onSubmit={send}
        className={cn(
          'relative flex shrink-0 gap-2',
          picking && gifs && gifKey !== null && 'pointer-coarse:hidden',
        )}
      >
        <label htmlFor={inputId} className="sr-only">
          Message to the table
        </label>
        <Input
          ref={input}
          id={inputId}
          value={text}
          maxLength={MAX_CHAT_CHARS}
          autoComplete="off"
          enterKeyHint="send"
          placeholder="Say something"
          aria-autocomplete="list"
          aria-controls={open ? listId : undefined}
          aria-activedescendant={open ? completionId(listId, at) : undefined}
          onChange={(event) =>
            change(event.target.value, event.target.selectionStart ?? event.target.value.length)
          }
          onSelect={(event) => setCaret(event.currentTarget.selectionStart ?? 0)}
          onKeyDown={keyDown}
          className="pr-10 pointer-coarse:pr-12"
        />
        <div className="relative w-0">
          <button
            type="button"
            aria-label={picking ? 'Close the emoji' : gifKey === null ? 'Emoji' : 'Emoji and GIFs'}
            aria-expanded={picking}
            onClick={() => {
              setPicking(!picking)
              if (gifKey !== null) GIFS.load().catch(() => undefined)
            }}
            className="absolute top-0 right-2 flex size-9 items-center justify-center rounded-md text-muted-foreground outline-primary hover:text-foreground focus-visible:outline-2 pointer-coarse:size-11"
          >
            <SmileIcon aria-hidden="true" className="size-5" />
          </button>
        </div>
        <Button type="submit" disabled={text.trim() === ''} className="pointer-coarse:h-11">
          Send
        </Button>
        {open && !picking ? (
          <CompletionList
            id={listId}
            label={named.length > 0 ? 'People' : 'Emoji'}
            rows={rows}
            active={at}
            onPick={pick}
          />
        ) : null}
        {/* Over the lines, so nothing moves when it comes and goes. */}
        <p
          role="status"
          data-slot="chat-refused"
          className="absolute inset-x-0 bottom-full mb-1 rounded-md border bg-popover px-2 py-1 text-sm text-popover-foreground shadow-e1 empty:hidden"
        >
          {reason ?? (picking && gifs ? null : keptProblem)}
        </p>
      </form>
    </div>
  )
}
