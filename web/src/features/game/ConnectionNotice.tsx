import { Link } from '@tanstack/react-router'
import { LoaderCircle } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { ElementType, ReactNode } from 'react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button, buttonVariants } from '@/components/ui/button'
import { takeNewerPage } from '@/lib/newPage'
import { cn } from '@/lib/utils'
import { OLD_PAGE_TEXT } from '@/net/socket'
import { UNREACHABLE_AFTER } from './connection'
import type { Connection } from './connection'

interface ConnectionNoticeProps {
  connection: Exclude<Connection, { kind: 'open' }>
  /** The only thing on the page, so its title is the page's main heading. */
  standalone: boolean
  /** REST says the game does not exist, which makes a stale link the likely culprit. */
  missing: boolean
  /** What opened the socket: a seat link (the default) or the signed-in session, which has other ways to go wrong. */
  via?: 'link' | 'session'
  /** Starts again from the first attempt. */
  onRetry(): void
  /** One line over the table's top bar, where a phone shows no life total and no zone; the rest opens on a press. */
  line?: boolean
  /** Loads the page again, which is all that helps a page from before an update. */
  onReload?(): void
}

interface Words {
  title: string
  body: ReactNode
  /** The label of the button that tries again, if there is one. */
  retry?: string
  /** Waiting will not help: announce it as an alert, with the title in the warning colour when `bad`. */
  alert: boolean
  bad?: boolean
}

function unreachableBody(via: 'link' | 'session', missing: boolean): ReactNode {
  if (via === 'session') {
    return (
      <>
        <p>
          The page tried {UNREACHABLE_AFTER} times and is still trying in the background. The server may be
          down or restarting, your network may be offline, you may have been signed out, or no seat in this
          game is saved to your account.
        </p>
        <p className="mt-2">
          {missing
            ? 'The server also says this game does not exist. A game that has finished is only kept in My games as a record, and one that nobody has joined for a long time is removed.'
            : 'If you have a seat link for this game, open it once while signed in and the seat is saved to your account.'}
        </p>
      </>
    )
  }
  return (
    <>
      <p>
        The page tried {UNREACHABLE_AFTER} times and is still trying in the background. The server may be down
        or restarting, your network may be offline, or this seat link may be wrong or out of date.
      </p>
      {missing ? (
        <p className="mt-2">
          The server also says this game does not exist, so the link is probably out of date. Ask the host for
          a new one.
        </p>
      ) : null}
    </>
  )
}

function wordsFor(
  connection: ConnectionNoticeProps['connection'],
  missing: boolean,
  via: 'link' | 'session',
): Words {
  switch (connection.kind) {
    case 'connecting':
      return { title: 'Connecting to the game…', body: null, alert: false }
    case 'reconnecting':
      return {
        title: `Connection lost. Reconnecting… (attempt ${connection.attempt})`,
        body: 'The game waits for you. This page will carry on by itself once the connection is back.',
        alert: false,
      }
    case 'unreachable':
      return {
        title: 'Cannot reach the game',
        body: unreachableBody(via, missing),
        retry: 'Try again now',
        alert: true,
        bad: true,
      }
    case 'replaced':
      return {
        title: 'This seat is open somewhere else',
        body: connection.reason ?? 'Another window or tab took this seat over.',
        retry: 'Use this window instead',
        alert: true,
      }
    case 'stopped':
      if (connection.reason === OLD_PAGE_TEXT)
        return {
          title: 'The game was updated',
          body: connection.reason,
          retry: 'Load the page again',
          alert: true,
        }
      return {
        title: 'The connection ended',
        body: connection.reason ?? 'The server closed the connection.',
        retry: 'Connect again',
        alert: true,
        bad: true,
      }
    case 'closed':
      return {
        title: connection.reason ?? 'The host closed this game.',
        body: 'Nobody can join it any more. Go back to Play to join another game, or create your own.',
        alert: true,
      }
  }
}

/** What a phone's table says of a lost connection: one line in the top bar's place, and the rest under it on a press. */
function NoticeLine({ words: { title, body, retry, bad }, onRetry }: { words: Words; onRetry: () => void }) {
  const [open, setOpen] = useState(false)
  return (
    <div role={retry === undefined ? 'status' : 'alert'} data-slot="notice-line" className="text-sm">
      <div className="flex h-11 items-center gap-2 border-b-[3px] border-border bg-muted px-3 low:h-8">
        {retry === undefined ? (
          <LoaderCircle aria-hidden="true" className="size-4 shrink-0 motion-safe:animate-spin" />
        ) : null}
        <h2 className={cn('min-w-0 flex-1 truncate font-medium', bad === true && 'text-destructive')}>
          {title}
        </h2>
        {retry === undefined ? null : (
          <Button type="button" size="xs" className="hit-area" onClick={onRetry}>
            {retry}
          </Button>
        )}
        {body === null ? null : (
          <Button
            type="button"
            size="xs"
            variant="ghost"
            className="hit-area"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? 'Less' : 'More'}
          </Button>
        )}
      </div>
      {open ? <div className="border-b bg-popover px-3 py-2 shadow-e2">{body}</div> : null}
    </div>
  )
}

/**
 * Says where the connection stands when it is not open, and offers a way forward when waiting will not help. A page from
 * before an update takes the new one by itself (`takeNewerPage`); its button does it at once.
 */
export function ConnectionNotice({
  connection,
  standalone,
  missing,
  via = 'link',
  line = false,
  onRetry,
  onReload = () => location.reload(),
}: ConnectionNoticeProps) {
  const old = connection.kind === 'stopped' && connection.reason === OLD_PAGE_TEXT
  useEffect(() => {
    if (old) void takeNewerPage()
  }, [old])
  const words = wordsFor(connection, missing, via)
  const { title, body, retry, alert, bad } = words
  if (line) return <NoticeLine words={words} onRetry={old ? onReload : onRetry} />
  const Heading: ElementType = standalone ? 'h1' : 'h2'
  const heading = (
    <Heading
      className={cn(
        standalone ? 'text-2xl font-semibold tracking-tight' : 'font-medium',
        bad === true && 'text-destructive',
      )}
    >
      {title}
    </Heading>
  )
  if (!alert) {
    return (
      <div role="status" className="flex items-start gap-3 rounded-xl bg-muted p-4 text-sm">
        {/* One line tall, so the spinner sits beside the first line of the title. */}
        <span className={cn('flex shrink-0 items-center', standalone ? 'h-8' : 'h-5')}>
          <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
        </span>
        <div className="grid gap-1">
          {heading}
          {body === null ? null : <p className="text-muted-foreground">{body}</p>}
        </div>
      </div>
    )
  }
  return (
    <Alert variant={bad === true ? 'destructive' : 'default'} className="gap-2 p-4">
      {heading}
      <AlertDescription className="text-foreground">{body}</AlertDescription>
      <div className="mt-2 flex flex-wrap gap-2">
        {retry === undefined ? null : (
          <Button type="button" onClick={old ? onReload : onRetry}>
            {retry}
          </Button>
        )}
        {connection.kind === 'unreachable' && via === 'session' ? (
          <Link to="/games" className={buttonVariants({ variant: 'outline' })}>
            My games
          </Link>
        ) : null}
        {connection.kind === 'closed' ? (
          <Link to="/" className={buttonVariants()}>
            Back to Play
          </Link>
        ) : null}
        {connection.kind === 'unreachable' ? (
          <Link to="/new" className={buttonVariants({ variant: 'outline' })}>
            Create a new game
          </Link>
        ) : null}
        {connection.kind === 'closed' ? (
          <Link to="/new" className={buttonVariants({ variant: 'outline' })}>
            Create game
          </Link>
        ) : null}
      </div>
    </Alert>
  )
}
