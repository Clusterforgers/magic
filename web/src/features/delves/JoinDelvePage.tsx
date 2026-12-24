/** `/delves/join/$code`: the page an invite link of a delve opens; one press joins the party. */
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { CircleAlertIcon } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button, buttonVariants } from '@/components/ui/button'
import { SignedInOnly } from '@/features/tournaments/SignedInOnly'
import { usePageTitle } from '@/hooks/usePageTitle'
import { DelveError, delvesApi } from '@/net/delves'
import type { DelvesApi } from '@/net/delves'
import { delveJoinPath } from './joinLink'
import { errorText } from './words'

/** Why the party could not be joined, in words that say what to do. */
const refusal = (error: unknown): string =>
  error instanceof DelveError && error.status === 404
    ? 'No party has this code. Ask your friend for a new link.'
    : errorText(error)

function JoinParty({ code, client }: { code: string; client: DelvesApi }) {
  const navigate = useNavigate()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const join = useRef<HTMLButtonElement>(null)
  useEffect(() => join.current?.focus(), [])

  const go = (): void => {
    if (busy) return
    setBusy(true)
    setError(null)
    client
      .join(code)
      .then((view) => navigate({ to: '/delves/$delveId', params: { delveId: view.id } }))
      .catch((caught: unknown) => {
        setBusy(false)
        setError(refusal(caught))
      })
  }

  return (
    <div className="surface grid justify-items-start gap-4 p-4">
      <dl className="grid gap-1">
        <dt className="text-sm text-muted-foreground">Invite code</dt>
        <dd data-slot="join-code" className="font-mono text-2xl tracking-widest [overflow-wrap:anywhere]">
          {code}
        </dd>
      </dl>
      {error === null ? null : (
        <Alert variant="destructive">
          <CircleAlertIcon aria-hidden="true" />
          <AlertTitle>Could not join</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      <div className="flex flex-wrap gap-2">
        <Button ref={join} size="lg" loading={busy} onClick={go}>
          Join the party
        </Button>
        <Link to="/delves" className={buttonVariants({ size: 'lg', variant: 'outline' })}>
          All delves
        </Link>
      </div>
    </div>
  )
}

/** The page for one invite code; a visitor signs in first and comes back to it. */
export function JoinDelvePage({ code, client = delvesApi }: { code: string; client?: DelvesApi }) {
  usePageTitle('Join a delve')
  return (
    <PageShell className="grid gap-6">
      <div className="grid gap-1">
        <h1 className="text-2xl font-semibold tracking-tight">Join a delve</h1>
        <p className="text-sm text-muted-foreground">
          Beat a line of bosses together. You choose a Commander deck next.
        </p>
      </div>
      <SignedInOnly next={delveJoinPath(code)} what="delves">
        <JoinParty code={code} client={client} />
      </SignedInOnly>
    </PageShell>
  )
}

/** The route component: the page for the code of the path. */
export function JoinDelveRoute() {
  const { code } = useParams({ from: '/delves_/join/$code' })
  return <JoinDelvePage key={code} code={code} />
}
