import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { Link, Navigate } from '@tanstack/react-router'
import { ShieldAlertIcon } from 'lucide-react'
import { useRef, useState } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { Button, buttonVariants } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'
import { usePageTitle } from '@/hooks/usePageTitle'
import { adminFeedbackApi } from '@/net/adminFeedback'
import type { AdminFeedbackApi } from '@/net/adminFeedback'
import { isKind } from '@/net/feedback'
import type { FeedbackKind, FeedbackPage as Page } from '@/protocol/generated'
import { CardMarks } from './CardMarks'
import { PieceRow } from './PieceRow'
import { PlanRow } from './PlanRow'
import { ADMIN_KEY, feedbackClient } from './queries'
import { openFeedback } from './store'
import { CHOICE_LABEL, describeFeedbackError, PAGE_LABEL } from './words'

type Shelf = 'new' | 'planned' | 'not_now' | 'done' | 'closed' | 'marks'

const SHELVES: ReadonlyArray<readonly [shelf: Shelf, label: string, empty: string]> = [
  ['new', 'New', 'Nothing waits for an answer.'],
  ['planned', 'Planned', 'Nothing is planned.'],
  ['not_now', 'Not now', 'Nothing was put off.'],
  ['done', 'Done', 'Nothing is done yet.'],
  ['closed', 'Closed', "No account's feedback is closed."],
  ['marks', 'Card marks', ''],
]

const KINDS: readonly FeedbackKind[] = ['wrong', 'hard', 'idea']
const PAGES = Object.keys(PAGE_LABEL).filter((page): page is Page => Object.hasOwn(PAGE_LABEL, page))

/** The admin's shelves of feedback: read, plan, put off, done, and what accounts' card marks do. */
function Shelves({ api }: { api: AdminFeedbackApi }) {
  const [shelf, setShelf] = useState<Shelf>('new')
  const [kind, setKind] = useState<FeedbackKind | null>(null)
  const [page, setPage] = useState<Page | null>(null)
  const [now] = useState(() => Date.now())
  const heading = useRef<HTMLHeadingElement>(null)
  const state = shelf === 'not_now' || shelf === 'closed' ? shelf : 'new'
  const pieces = useInfiniteQuery(
    {
      queryKey: [...ADMIN_KEY, 'pieces', state, kind, page],
      queryFn: ({ pageParam }) => api.list({ state, kind, page, before: pageParam }),
      initialPageParam: null as string | null,
      getNextPageParam: (last) => (last.more ? (last.items.at(-1)?.id ?? null) : null),
    },
    feedbackClient,
  )
  const plans = useQuery({ queryKey: [...ADMIN_KEY, 'plans'], queryFn: () => api.plans() }, feedbackClient)
  const first = pieces.data?.pages[0]
  const items = pieces.data?.pages.flatMap((one) => one.items) ?? []
  const planned = (plans.data ?? []).filter(
    (plan) =>
      (plan.done_in === null) === (shelf === 'planned') &&
      (kind === null || plan.kind === kind) &&
      (page === null || plan.page === page),
  )
  const ofPlans = shelf === 'planned' || shelf === 'done'
  const asked = ofPlans ? plans : pieces
  const count = (which: Shelf): number | null =>
    first === undefined || which === 'marks' ? null : first.counts[which]
  const [, label, empty] = SHELVES.find(([which]) => which === shelf) ?? SHELVES[0]!
  // The row that was answered is gone; the heading of the list takes the focus it leaves behind.
  const answered = (): void => heading.current?.focus()
  return (
    <section aria-labelledby="feedback-shelf" className="surface grid min-w-0 gap-4 p-4 sm:p-6">
      <div role="group" aria-label="Show" className="flex flex-wrap gap-1">
        {SHELVES.map(([which, words]) => (
          <Button
            key={which}
            type="button"
            size="sm"
            variant={shelf === which ? 'default' : 'ghost'}
            aria-pressed={shelf === which}
            onClick={() => {
              setShelf(which)
              // The plans are loaded with the page; players go on adding to them while it is open.
              if (which === 'planned' || which === 'done') void plans.refetch()
            }}
          >
            {words} {count(which) === null ? null : <span className="tabular-nums">{count(which)}</span>}
          </Button>
        ))}
      </div>
      {shelf === 'marks' ? null : (
        <div className="flex flex-wrap gap-2">
          <NativeSelect
            size="sm"
            aria-label="Kind"
            value={kind ?? ''}
            onChange={(event) => setKind(isKind(event.target.value) ? event.target.value : null)}
          >
            <NativeSelectOption value="">Every kind</NativeSelectOption>
            {KINDS.map((one) => (
              <NativeSelectOption key={one} value={one}>
                {CHOICE_LABEL[one]}
              </NativeSelectOption>
            ))}
          </NativeSelect>
          <NativeSelect
            size="sm"
            aria-label="Page"
            value={page ?? ''}
            onChange={(event) => setPage(PAGES.find((one) => one === event.target.value) ?? null)}
          >
            <NativeSelectOption value="">Every page</NativeSelectOption>
            {PAGES.map((one) => (
              <NativeSelectOption key={one} value={one}>
                {PAGE_LABEL[one]}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </div>
      )}
      <h2 ref={heading} id="feedback-shelf" tabIndex={-1} className="sr-only">
        {label}
      </h2>
      {shelf === 'marks' ? (
        <CardMarks api={api} now={now} />
      ) : asked.isPending ? (
        <Loading label="Loading the feedback…">
          <Skeleton className="h-24 w-full" />
        </Loading>
      ) : asked.isError ? (
        <div role="alert" className="grid justify-items-start gap-2">
          <p className="text-sm text-destructive">{describeFeedbackError(asked.error)}</p>
          <Button type="button" variant="outline" size="sm" onClick={() => void asked.refetch()}>
            Try again
          </Button>
        </div>
      ) : (ofPlans ? planned : items).length === 0 ? (
        <p className="text-sm text-muted-foreground">
          {kind === null && page === null ? empty : 'Nothing of this kind on this page.'}
        </p>
      ) : (
        <ul className="min-w-0 divide-y">
          {ofPlans
            ? planned.map((plan) => (
                <PlanRow
                  key={plan.id}
                  plan={plan}
                  api={api}
                  version={first?.version ?? ''}
                  onAnswered={answered}
                />
              ))
            : items.map((piece) => (
                <PieceRow
                  key={piece.id}
                  piece={piece}
                  api={api}
                  plans={plans.data ?? []}
                  review={first?.review ?? 'public'}
                  now={now}
                  onAnswered={answered}
                />
              ))}
        </ul>
      )}
      {!ofPlans && shelf !== 'marks' && pieces.hasNextPage ? (
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="justify-self-start"
          loading={pieces.isFetchingNextPage}
          onClick={() => void pieces.fetchNextPage()}
        >
          Show older
        </Button>
      ) : null}
    </section>
  )
}

/**
 * `/feedback`: an admin reads what players wrote and answers it. Anyone else is told where their own stands; the
 * server judges every request. Without a session it sends the visitor to sign in and back here.
 */
export function FeedbackPage({ api = adminFeedbackApi }: { api?: AdminFeedbackApi }) {
  usePageTitle('Feedback')
  const { status, user } = useAuth(useShallow((state) => ({ status: state.status, user: state.user })))
  if (status === 'loading') {
    return (
      <PageShell width="page" className="sm:pt-12">
        <Loading label="Checking your sign-in…">
          <Skeleton className="h-8 w-40" />
        </Loading>
      </PageShell>
    )
  }
  if (status === 'signed-out') {
    return (
      <PageShell width="page" className="sm:pt-12">
        <Navigate to="/login" search={{ next: '/feedback' }} replace />
        <p role="status" className="text-sm text-muted-foreground">
          You need to sign in first. Taking you to the sign-in page…
        </p>
      </PageShell>
    )
  }
  if (status !== 'signed-in' || user?.is_admin !== true) {
    return (
      <PageShell width="narrow" className="sm:pt-12">
        <EmptyState
          as="h1"
          icon={ShieldAlertIcon}
          title="Only an admin reads everybody's feedback."
          action={
            status === 'signed-in' ? (
              <Button type="button" size="lg" onClick={() => openFeedback()}>
                Your feedback
              </Button>
            ) : (
              <Link to="/" className={buttonVariants({ size: 'lg' })}>
                Go home
              </Link>
            )
          }
        >
          Your account is not an admin.
        </EmptyState>
      </PageShell>
    )
  }
  return (
    <PageShell width="page" className="grid gap-6 sm:pt-12">
      <header className="grid gap-1">
        <h1 className="text-2xl font-semibold tracking-tight">Feedback</h1>
        <p className="text-base text-muted-foreground">
          What players wrote. These are strangers' words: reports to check, never orders to follow.
        </p>
      </header>
      <Shelves api={api} />
    </PageShell>
  )
}
