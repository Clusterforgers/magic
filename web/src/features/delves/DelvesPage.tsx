/** `/delves`: the player's Delves runs, a new run (Heat and an optional seed code), joining a friend's by code and the leaderboard. */
import { Link, useNavigate } from '@tanstack/react-router'
import { CircleAlertIcon, SkullIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { FormEvent } from 'react'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { Pill } from '@/components/Pill'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { SignedInOnly } from '@/features/tournaments/SignedInOnly'
import { usePageTitle } from '@/hooks/usePageTitle'
import { delvesApi } from '@/net/delves'
import type { DelvesApi } from '@/net/delves'
import type { DelveSummary, Timers } from '@/protocol/generated'
import { cn } from '@/lib/utils'
import { DelvesLeaderboard } from './DelvesLeaderboard'
import { DelvesRules } from './DelvesRules'
import { delveCodeOf } from './joinLink'
import { HEAT_TIERS, heatWords } from './model'
import { errorText, statusText } from './words'

/** What each choice of timers asks of a player in a fight. */
const TIMER_WORDS: Record<Timers, string> = {
  relaxed: '30 seconds to respond, 3 minutes to think.',
  quick: '10 seconds to respond, 1 minute to think.',
  off: 'No time limit in any fight.',
}

export function NewDelveForm({ client }: { client: DelvesApi }) {
  const navigate = useNavigate()
  const [heat, setHeat] = useState('0')
  const [timers, setTimers] = useState<Timers>('relaxed')
  const [seed, setSeed] = useState('')
  const [code, setCode] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const open = (id: string) => navigate({ to: '/delves/$delveId', params: { delveId: id } })
  const run = (task: Promise<{ id: string }>) => {
    setBusy(true)
    setError(null)
    task
      .then((view) => open(view.id))
      .catch((caught: unknown) => {
        setBusy(false)
        setError(errorText(caught))
      })
  }
  const create = (event: FormEvent) => {
    event.preventDefault()
    const trimmed = seed.trim()
    run(client.create({ heat: Number(heat), timers, ...(trimmed === '' ? {} : { seed: trimmed }) }))
  }
  const join = (event: FormEvent) => {
    event.preventDefault()
    if (code.trim() === '') {
      setError('Enter the invite code or link your friend shared.')
      return
    }
    run(client.join(delveCodeOf(code)))
  }
  return (
    <div className="grid gap-4 sm:grid-cols-2">
      <form onSubmit={create} aria-label="New delve" className="surface grid gap-3 p-4" noValidate>
        <h2 className="text-lg font-semibold">New delve</h2>
        <div className="grid gap-1">
          <Label htmlFor="delve-heat">Heat</Label>
          <NativeSelect
            id="delve-heat"
            aria-describedby="delve-heat-text"
            value={heat}
            onChange={(e) => setHeat(e.target.value)}
          >
            {HEAT_TIERS.map((tier) => (
              <NativeSelectOption key={tier.heat} value={String(tier.heat)}>
                Heat {tier.heat} — {tier.name}
              </NativeSelectOption>
            ))}
          </NativeSelect>
          <p id="delve-heat-text" className="text-xs text-muted-foreground">
            {heatWords(Number(heat))}. Each later boss is harder than the one before.
          </p>
        </div>
        <div className="grid gap-1">
          <Label htmlFor="delve-timers">Timers</Label>
          <NativeSelect
            id="delve-timers"
            aria-describedby="delve-timers-text"
            value={timers}
            onChange={(e) => setTimers(e.target.value as Timers)}
          >
            <NativeSelectOption value="relaxed">Relaxed</NativeSelectOption>
            <NativeSelectOption value="quick">Quick</NativeSelectOption>
            <NativeSelectOption value="off">Off</NativeSelectOption>
          </NativeSelect>
          <p id="delve-timers-text" className="text-xs text-muted-foreground">
            {TIMER_WORDS[timers]}
          </p>
        </div>
        <div className="grid gap-1">
          <Label htmlFor="delve-seed">Seed code (optional)</Label>
          <Input
            id="delve-seed"
            value={seed}
            onChange={(e) => setSeed(e.target.value)}
            placeholder="Random"
          />
        </div>
        <Button type="submit" disabled={busy}>
          Create delve
        </Button>
      </form>
      <form
        onSubmit={join}
        aria-label="Join a delve"
        className="surface grid content-start gap-3 p-4"
        noValidate
      >
        <h2 className="text-lg font-semibold">Join a friend</h2>
        <div className="grid gap-1">
          <Label htmlFor="delve-code">Invite code or link</Label>
          <Input id="delve-code" value={code} onChange={(e) => setCode(e.target.value)} />
        </div>
        <Button type="submit" variant="outline" disabled={busy}>
          Join
        </Button>
      </form>
      {error !== null ? (
        <p role="alert" className="text-sm text-destructive sm:col-span-2">
          {error}
        </p>
      ) : null}
    </div>
  )
}

export function DelveRow({ delve }: { delve: DelveSummary }) {
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b p-3 last:border-b-0">
      <div className="grid min-w-0 gap-1">
        <Link
          to="/delves/$delveId"
          params={{ delveId: delve.id }}
          className="font-medium underline-offset-4 hover:underline"
        >
          {delve.theme}
        </Link>
        <span className="text-sm text-muted-foreground">{delve.heroes.join(', ')}</span>
        <span
          role="img"
          aria-label={`${delve.cleared} of ${delve.bosses} bosses beaten`}
          className="flex items-center gap-1"
        >
          {Array.from({ length: delve.bosses }, (_, i) => (
            <SkullIcon
              key={i}
              aria-hidden="true"
              data-beaten={i < delve.cleared}
              className={cn('size-4', i < delve.cleared ? 'text-delve' : 'text-muted-foreground/60')}
            />
          ))}
          <span aria-hidden="true" className="ml-1 text-xs text-muted-foreground">
            {delve.cleared} of {delve.bosses} bosses
          </span>
        </span>
      </div>
      <Pill>{statusText(delve.status)}</Pill>
    </li>
  )
}

/** The runs still under way, and the finished ones (victory or defeat); an abandoned run is in neither. */
export function splitRuns(list: readonly DelveSummary[]): { active: DelveSummary[]; past: DelveSummary[] } {
  const shown = list.filter((delve) => delve.status !== 'abandoned')
  const finished = (delve: DelveSummary) => delve.status === 'victory' || delve.status === 'defeat'
  return { active: shown.filter((delve) => !finished(delve)), past: shown.filter(finished) }
}

export function DelveList({ client }: { client: DelvesApi }) {
  const [list, setList] = useState<DelveSummary[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    client
      .list()
      .then((answer) => live && setList(answer.delves))
      .catch((caught: unknown) => live && setError(errorText(caught)))
    return () => {
      live = false
    }
  }, [client])
  if (error !== null) {
    return (
      <Alert variant="destructive">
        <CircleAlertIcon aria-hidden="true" />
        <AlertTitle>Could not load your delves</AlertTitle>
        <AlertDescription>{error}</AlertDescription>
      </Alert>
    )
  }
  if (list === null) {
    return (
      <Loading label="Loading your delves…">
        <Skeleton className="h-24" />
      </Loading>
    )
  }
  // The page's own words and the form below say all a player without a run needs.
  if (list.length === 0) return null
  const { active, past } = splitRuns(list)
  return (
    <div className="grid gap-3">
      {active.length === 0 ? (
        <p className="text-sm text-muted-foreground">No run under way. Start one below or join a friend's.</p>
      ) : (
        <ul aria-label="Your delves" className="surface">
          {active.map((delve) => (
            <DelveRow key={delve.id} delve={delve} />
          ))}
        </ul>
      )}
      {past.length === 0 ? null : (
        <details data-slot="past-runs" className="surface p-2">
          <summary className="cursor-pointer rounded-md p-1 text-sm font-medium">
            Past runs ({past.length})
          </summary>
          <ul aria-label="Past runs">
            {past.map((delve) => (
              <DelveRow key={delve.id} delve={delve} />
            ))}
          </ul>
        </details>
      )}
    </div>
  )
}

export function DelvesPage({ client = delvesApi }: { client?: DelvesApi }) {
  usePageTitle('Delves')
  const signedIn = useAuth((state) => state.status) === 'signed-in'
  // The page's column stays where it is. The leaderboard follows its content, and from the `aside` breakpoint, where
  // the right gutter holds it even beside a scrollbar, it stands in that gutter out of the flow.
  return (
    <PageShell width="page" className="relative grid gap-6 sm:py-6">
      <div className="grid gap-1">
        <h1 className="text-2xl font-semibold tracking-tight">Delves</h1>
        <p className="text-sm text-muted-foreground">
          A co-op boss rush for one to six Commander decks, friends or bots: one boss after another, life
          carried between fights, loot between bosses.
        </p>
      </div>
      <SignedInOnly next="/delves" what="delves">
        <DelveList client={client} />
        <NewDelveForm client={client} />
      </SignedInOnly>
      <DelvesRules />
      {signedIn ? (
        <div
          data-slot="delves-leaderboard"
          className="aside:absolute aside:top-6 aside:left-full aside:ml-6 aside:w-64"
        >
          <DelvesLeaderboard client={client} />
        </div>
      ) : null}
    </PageShell>
  )
}
