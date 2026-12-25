import { CopyButton } from '@/components/CopyButton'
import { Button } from '@/components/ui/button'
import { anchor } from '@/features/learn/anchors'
import { codeText, joinLinkUrl } from '@/lib/joinCode'
import type { HostInvites } from './useHostInvites'

/** The host's first job in a new lobby, beside its heading: one press copies the invite link. Nothing without a code. */
export function CopyInvite({ invites }: { invites: HostInvites }) {
  if (invites.code === null) {
    // Its place is kept while the server is asked, so the heading's row does not grow under the player.
    return invites.state === 'asking' ? (
      <span aria-hidden="true" className="invisible inline-flex h-7 pointer-coarse:h-11" />
    ) : null
  }
  return (
    <CopyButton text={joinLinkUrl(window.location.origin, invites.code)} label="Copy invite link">
      Copy invite link
    </CopyButton>
  )
}

/** The host's way to bring friends in: the invite link and the join code, each with a copy button. */
export function JoinInvite({ invites }: { invites: HostInvites }) {
  const { code, state, retry } = invites
  // A game made with a link for every seat has no open seat to take by code; its links are listed beside this.
  if (code === null && state !== 'failed') return null
  const shown = code === null ? null : codeText(code)
  const link = code === null ? null : joinLinkUrl(window.location.origin, code)
  return (
    <section
      aria-labelledby="invite-title"
      data-slot="join-invite"
      {...anchor('lobby.invite')}
      className="surface grid gap-2 p-4 max-sm:grid-cols-[auto_minmax(0,1fr)] max-sm:items-center max-sm:gap-x-3 max-sm:py-2"
    >
      <div>
        <h2 id="invite-title" className="text-lg font-semibold max-sm:text-sm">
          Invite players
        </h2>
        {shown === null ? null : (
          <p className="text-sm text-muted-foreground max-sm:hidden">
            Share the link, or the code to type on Play.
          </p>
        )}
      </div>
      {shown === null || link === null ? (
        <div data-slot="invite-missing" className="flex flex-wrap items-center justify-between gap-2">
          <p role="alert" className="text-sm">
            The invite link could not be loaded.
          </p>
          <Button type="button" variant="outline" size="sm" onClick={retry}>
            Retry
          </Button>
        </div>
      ) : (
        // On a phone the heading's Copy invite link is the one way to the link; the code is there to read out.
        <dl className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2 max-sm:grid-cols-[minmax(0,1fr)_auto]">
          <dt className="text-xs text-muted-foreground max-sm:hidden">Link</dt>
          <dd className="min-w-0 max-sm:hidden">
            <a
              data-slot="invite-link"
              href={link}
              className="block rounded-md bg-muted px-2 py-2 font-mono text-xs break-all underline-offset-2 hover:underline"
            >
              {link}
            </a>
          </dd>
          <dd className="max-sm:hidden">
            <CopyButton text={link} label="Copy link">
              Copy
            </CopyButton>
          </dd>
          <dt className="text-xs text-muted-foreground max-sm:sr-only">Code</dt>
          <dd className="max-sm:text-right">
            <span data-slot="invite-code" className="font-mono text-lg tracking-widest max-sm:text-base">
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
