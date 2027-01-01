import { BookOpenIcon, CheckIcon, CircleHelpIcon, XIcon } from 'lucide-react'
import { useEffect, useId, useRef, useState } from 'react'
import { anchor } from '@/features/learn/anchors'
import { Kbd } from '@/components/Kbd'
import { Loading } from '@/components/Loading'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { CardPicture, HoverPicture } from '@/features/cards/CardPicture'
import { describeDeckError } from '@/features/decks/errors'
import { cn } from '@/lib/utils'
import type { ReadsApi } from '@/net/reads'
import type { ReadCard, ReadVerdict } from '@/protocol/generated'
import {
  MAX_READ_NOTE_CHARS,
  READ_DELAY_MS,
  STATE_WORDS,
  countsLine,
  lookLine,
  noteProblem,
  verdictKey,
} from './model'
import { ReadSheet } from './ReadSheet'
import { isStaleRead, useReadCard } from './useReadCard'

interface ReadCardViewProps {
  /** The read endpoints. */
  api: Pick<ReadsApi, 'get' | 'judge' | 'pass'>
  /** The card to read. */
  oracleId: string
  /** Hears of every verdict the server took, with the card as it stands after it. */
  onJudged?: (card: ReadCard, verdict: ReadVerdict) => void
  /** Hears that the reader is not sure and left the card to another one; without it the page does not offer that. */
  onPassed?: (card: ReadCard) => void
  /** Whether C, W and N give an answer: off while another card or dialog has the keys. */
  keys?: boolean
  /** The level of the card's name. */
  heading?: 'h2' | 'h3'
  /** Whether the card's name is drawn: off where a dialog title already names it. */
  named?: boolean
  /** Whether the card's picture is drawn beside its rules: off in a dialog over the table, which shows the card already. */
  picture?: boolean
  /** Classes of the verdict bar: a dialog keeps it stuck to its foot while the clauses scroll. */
  verdictClassName?: string
}

/** True once the card has been in view for `READ_DELAY_MS`; starts again for every new draft. */
function useReadDelay(hash: string | null): boolean {
  const [readyFor, setReadyFor] = useState<string | null>(null)
  useEffect(() => {
    if (hash === null) return
    const timer = window.setTimeout(() => setReadyFor(hash), READ_DELAY_MS)
    return () => window.clearTimeout(timer)
  }, [hash])
  return hash !== null && readyFor === hash
}

function MineLine({ card }: { card: ReadCard }) {
  const mine = card.mine
  if (mine === null) return null
  const said = mine.verdict === 'correct' ? 'You found it correct' : 'You found it wrong'
  return (
    <p data-slot="read-mine" className="text-sm text-muted-foreground">
      {mine.current ? `${said}.` : `${said} before the rules changed; read the new version.`}
      {mine.verdict === 'wrong' && mine.note !== null ? ` “${mine.note}”` : ''}
    </p>
  )
}

/** What puzzled the readers who left the card to somebody else: where the next one looks first. */
function PuzzledLines({ card }: { card: ReadCard }) {
  return card.puzzled?.map((note) => (
    <p key={note} data-slot="read-puzzled" className="text-sm [overflow-wrap:anywhere] text-foreground">
      <span className="text-muted-foreground">Another reader was not sure:</span> “{note}”
    </p>
  ))
}

/** What a note under the answers is for: it says what is wrong, or what puzzles a reader who leaves the card. */
const NOTES = {
  wrong: { label: 'What do the rules do wrong?', button: 'Send: reads wrong' },
  unsure: {
    label: 'What puzzles you? The next reader sees it, without your name.',
    button: 'Send: not sure',
  },
} as const

interface VerdictProps {
  card: ReadCard
  ready: boolean
  sending: ReturnType<typeof useReadCard>['sending']
  send: (verdict: ReadVerdict, note: string | null) => void
  /** Leaves the card to another reader, with what puzzles this one; none where that is not offered. */
  pass?: (note?: string) => void
  reload: () => void
  keys: boolean
  className?: string
}

/** Correct, Wrong and Not sure, with their keys, the note a `wrong` needs and a pass may have, and what the server said. */
function VerdictBar({ card, ready, sending, send, pass, reload, keys, className }: VerdictProps) {
  const [noting, setNoting] = useState<keyof typeof NOTES | null>(null)
  const [note, setNote] = useState('')
  const [tried, setTried] = useState(false)
  const field = useId()
  const problemId = useId()
  const area = useRef<HTMLTextAreaElement>(null)
  const busy = sending.status === 'sending'
  const live = ready && !busy
  const problem = noteProblem(note)

  useEffect(() => {
    if (noting !== null) area.current?.focus()
  }, [noting])

  useEffect(() => {
    if (!keys) return
    const onKey = (event: KeyboardEvent): void => {
      const verdict = verdictKey(event)
      if (verdict === null || busy) return
      if (verdict === 'unsure') {
        if (pass === undefined) return
        event.preventDefault()
        pass()
        return
      }
      if (!live) return
      event.preventDefault()
      if (verdict === 'correct') send('correct', null)
      else setNoting('wrong')
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [keys, busy, live, send, pass])

  const submit = (): void => {
    setTried(true)
    if (problem !== null) return
    if (noting === 'unsure') {
      if (!busy) pass?.(note.trim())
    } else if (live) send('wrong', note.trim())
  }

  return (
    <div data-slot="read-verdict" {...anchor('review.verdict')} className={cn('grid gap-3', className)}>
      <p aria-live="polite" className="text-sm text-muted-foreground">
        {ready
          ? 'Does the game do what the card says?'
          : 'Read every clause first; you can judge in a moment.'}
      </p>
      {/* A phone has no keys to name; without them and the icons the three answers share one row. */}
      <div className="flex flex-wrap gap-2 max-sm:gap-1.5 max-sm:[&_kbd]:hidden max-sm:[&_button]:px-3 max-sm:[&_svg]:hidden">
        <Button
          data-verdict="correct"
          variant="outline"
          aria-disabled={!live}
          onClick={() => {
            if (live) send('correct', null)
          }}
        >
          <CheckIcon aria-hidden="true" />
          Reads right
          <Kbd aria-hidden="true">C</Kbd>
        </Button>
        <Button
          data-verdict="wrong"
          variant="outline"
          aria-disabled={!live}
          aria-expanded={noting === 'wrong'}
          onClick={() => {
            if (live) setNoting('wrong')
          }}
        >
          <XIcon aria-hidden="true" />
          Reads wrong
          <Kbd aria-hidden="true">W</Kbd>
        </Button>
        {pass === undefined ? null : (
          <Button
            data-verdict="unsure"
            variant="outline"
            aria-disabled={busy}
            onClick={() => {
              if (!busy) pass()
            }}
          >
            <CircleHelpIcon aria-hidden="true" />
            Not sure
            <Kbd aria-hidden="true">N</Kbd>
          </Button>
        )}
      </div>
      {pass === undefined || noting !== null ? null : (
        <Button
          type="button"
          variant="link"
          size="sm"
          className="h-auto w-fit justify-self-start px-0 text-muted-foreground max-sm:min-h-11"
          onClick={() => setNoting('unsure')}
        >
          Say what puzzles you
        </Button>
      )}
      {noting !== null ? (
        <form
          className="grid gap-2"
          onSubmit={(event) => {
            event.preventDefault()
            submit()
          }}
        >
          <label htmlFor={field} className="text-sm font-medium">
            {NOTES[noting].label}
          </label>
          <textarea
            id={field}
            ref={area}
            value={note}
            rows={3}
            maxLength={MAX_READ_NOTE_CHARS}
            aria-required="true"
            aria-invalid={tried && problem !== null}
            aria-describedby={problemId}
            className="min-h-20 w-full resize-y rounded-lg border border-input bg-background px-3 py-2 text-base text-foreground placeholder:text-muted-foreground"
            onChange={(event) => setNote(event.target.value)}
          />
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p id={problemId} aria-live="polite" className="text-xs text-muted-foreground tabular-nums">
              {tried && problem !== null ? problem : `${note.length} of ${MAX_READ_NOTE_CHARS}`}
            </p>
            <div className="flex gap-2">
              <Button type="button" variant="ghost" size="sm" onClick={() => setNoting(null)}>
                Cancel
              </Button>
              <Button type="submit" size="sm" aria-disabled={noting === 'wrong' ? !live : busy}>
                {NOTES[noting].button}
              </Button>
            </div>
          </div>
        </form>
      ) : null}
      {sending.status === 'failed' ? (
        <Alert variant="destructive" role="alert">
          <AlertTitle>
            {isStaleRead(sending.error) ? 'The rules changed' : 'The verdict was not saved'}
          </AlertTitle>
          <AlertDescription className="grid justify-items-start gap-2">
            <span>{describeDeckError(sending.error)}</span>
            {isStaleRead(sending.error) ? (
              <Button variant="outline" size="sm" onClick={reload}>
                Load the new version
              </Button>
            ) : null}
          </AlertDescription>
        </Alert>
      ) : null}
      {card.mine?.current === true && sending.status === 'sent' ? (
        <p role="status" className="text-sm font-medium">
          Saved. Thank you for reading.
        </p>
      ) : null}
    </div>
  )
}

/**
 * One card to read (docs/web.md, Reviewing cards): its name and read state, the read sheet, and the verdict. Correct and
 * Wrong wait `READ_DELAY_MS` after the card appears, a `wrong` needs a note, and a draft that changed meanwhile asks to
 * be loaded again.
 */
export function ReadCardView({
  api,
  oracleId,
  onJudged,
  onPassed,
  keys = true,
  heading: Heading = 'h2',
  named = true,
  picture = true,
  verdictClassName,
}: ReadCardViewProps) {
  const { load, sending, send, pass, reload } = useReadCard(api, oracleId, onJudged, onPassed)
  const ready = useReadDelay(load.status === 'ready' ? load.card.read_hash : null)

  if (load.status === 'loading') {
    return (
      <Loading label="Loading the card's rules…">
        <div className="grid gap-3">
          <Skeleton className="h-7 w-48" />
          <Skeleton className="h-24 w-full" />
          <Skeleton className="h-24 w-full" />
        </div>
      </Loading>
    )
  }
  if (load.status === 'missing') {
    return <p className="text-sm text-muted-foreground">This card has no draft of its rules to read now.</p>
  }
  if (load.status === 'error') {
    return (
      <Alert variant="destructive" role="alert">
        <AlertTitle>The card could not be loaded</AlertTitle>
        <AlertDescription className="grid justify-items-start gap-2">
          <span>{describeDeckError(load.error)}</span>
          <Button variant="outline" size="sm" onClick={reload}>
            Try again
          </Button>
        </AlertDescription>
      </Alert>
    )
  }
  const { card } = load
  const counts = countsLine(card)
  const look = lookLine(card)
  const body = (
    <>
      <header className="grid gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <BookOpenIcon aria-hidden="true" className="size-5 shrink-0 text-support-read" />
          {named ? <Heading className="text-xl font-semibold tracking-tight">{card.name}</Heading> : null}
          <Badge variant="outline" data-state={card.state}>
            {STATE_WORDS[card.state]}
          </Badge>
        </div>
        {counts === null ? null : <p className="text-sm text-muted-foreground">{counts}.</p>}
        {look === null ? null : <p className="text-sm text-foreground">{look}</p>}
        <MineLine card={card} />
        <PuzzledLines card={card} />
      </header>
      <ReadSheet sheet={card.sheet} name={card.name} />
      <VerdictBar
        card={card}
        ready={ready}
        sending={sending}
        send={send}
        pass={onPassed === undefined ? undefined : pass}
        reload={reload}
        keys={keys}
        className={verdictClassName}
      />
    </>
  )
  const mark = anchor('review.read')
  if (!picture) {
    return (
      <article {...mark} data-slot="read-card" data-oracle-id={card.oracle_id} className="grid gap-4">
        {body}
      </article>
    )
  }
  return (
    <article
      {...mark}
      data-slot="read-card"
      data-oracle-id={card.oracle_id}
      className="grid gap-4 md:grid-cols-[minmax(0,15rem)_minmax(0,1fr)] md:items-start md:gap-6"
    >
      <div data-slot="review-picture" className="mx-auto w-32 md:sticky md:top-4 md:w-full">
        <HoverPicture pin oracleId={card.oracle_id} name={card.name} className="w-full">
          <CardPicture
            oracleId={card.oracle_id}
            name={card.name}
            size="normal"
            alt=""
            eager
            className="w-full"
          />
        </HoverPicture>
      </div>
      <div className="grid min-w-0 gap-4">{body}</div>
    </article>
  )
}
