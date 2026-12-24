import { useState } from 'react'
import { anchor } from '@/features/learn/anchors'
import { CopyButton } from '@/components/CopyButton'
import { loadInvites } from '@/lib/invites'
import { codeText, joinLinkUrl } from '@/lib/joinCode'

/** The host's first job in a new lobby, beside its heading: one press copies the invite link. Nothing without a code. */
export function CopyInvite({ game }: { game: string }) {
  const [code] = useState(() => loadInvites(game)?.code)
  if (code === undefined) return null
  return (
    <CopyButton text={joinLinkUrl(window.location.origin, code)} label="Copy invite link">
      Copy invite link
    </CopyButton>
  )
}

/**
 * The host's way to bring friends in: the invite link and the join code, each with a copy button. The server shows
 * the code once, so it comes from this tab's `sessionStorage`; a tab that does not have it says so instead.
 */
export function JoinInvite({ game }: { game: string }) {
  // Read once: sessionStorage may be blocked, and the answer cannot change while the lobby is open.
  const [stored] = useState(() => loadInvites(game))
  // A game made with a link for every seat has no open seat to take by code; its links are listed beside this.
  if (stored !== null && stored.code === undefined) return null
  const code = stored?.code ?? null
  const shown = code === null ? null : codeText(code)
  const link = code === null ? null : joinLinkUrl(window.location.origin, code)
  return (
    <section
      aria-labelledby="invite-title"
      data-slot="join-invite"
      {...anchor('lobby.invite')}
      className="surface grid gap-2 p-4"
    >
      <div>
        <h2 id="invite-title" className="text-lg font-semibold">
          Invite players
        </h2>
        <p className="text-sm text-muted-foreground">Share the link, or the code to type on Play.</p>
      </div>
      {shown === null || link === null ? (
        <p data-slot="invite-missing" className="text-sm text-muted-foreground">
          The code is shown only in the browser tab that made the game, and this tab does not have it.
        </p>
      ) : (
        <dl className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2">
          <dt className="text-xs text-muted-foreground">Link</dt>
          <dd className="min-w-0">
            <a
              data-slot="invite-link"
              href={link}
              className="block rounded-md bg-muted px-2 py-2 font-mono text-xs break-all underline-offset-2 hover:underline"
            >
              {link}
            </a>
          </dd>
          <dd>
            <CopyButton text={link} label="Copy link">
              Copy
            </CopyButton>
          </dd>
          <dt className="text-xs text-muted-foreground">Code</dt>
          <dd>
            <span data-slot="invite-code" className="font-mono text-lg tracking-widest">
              {shown}
            </span>
          </dd>
          <dd>
            <CopyButton text={shown} label="Copy code">
              Copy
            </CopyButton>
          </dd>
        </dl>
      )}
    </section>
  )
}
