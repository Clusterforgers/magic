import { CircleAlertIcon, LayersIcon } from 'lucide-react'
import { useNavigate } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { useFitList } from '@/components/appChrome'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useQuickPlay } from '@/features/quickplay/useQuickPlay'
import { usePageTitle } from '@/hooks/usePageTitle'
import { api as sharedApi } from '@/net/api'
import type { Api } from '@/net/api'
import { useAuth } from '@/features/auth/context'
import { favouritesApi } from '@/net/favourites'
import type { FavouritesApi } from '@/net/favourites'
import { describeDeckError } from '@/features/decks/errors'
import { decksApi } from '@/net/decks'
import type { DecksApi } from '@/net/decks'
import { preconsApi } from '@/net/precons'
import type { PreconsApi } from '@/net/precons'
import type { PreconListItem } from '@/protocol/generated'
import { deckOfPrecon } from './ownDeck'
import { describePreconError, isUnavailable } from './errors'
import { countLine, filterPrecons, NO_FILTERS, setOptions } from './format'
import type { Filters } from './format'
import { PreconDialog } from './PreconDialog'
import { PreconFilters } from './PreconFilters'
import { PreconRows } from './PreconRows'
import { PRECON_SORT_CAPTION, sortPrecons, usePreconSort } from './sort'
import { useFavourites } from './useFavourites'
import { usePreconDetail } from './usePreconDetail'
import { usePrecons } from './usePrecons'

/** What `PreconsPage` takes. */
export interface PreconsPageProps {
  /** The precon calls; the shared client by default. */
  api?: Pick<PreconsApi, 'list' | 'get'>
  /** The call that makes a game; the shared client by default. */
  games?: Pick<Api, 'createGame' | 'listDecks'>
  /** The account's favourite precons; defaults to the server's. */
  favouritesApi?: FavouritesApi
  /** The call that stores a precon as the player's own deck; the shared client by default. */
  decks?: Pick<DecksApi, 'create'>
  /** The code of a precon to open at once: the way back from signing in, and from a game played with it. */
  opened?: string
}

/** A precon whose details are open. */
interface Details {
  precon: PreconListItem
  opener: HTMLElement | null
  /** False from the moment the dialog is asked to close until it has finished closing. */
  open: boolean
}

const UNCHANGED = { pending: false, problem: null }

// The shape of the list while it loads: a few rows like the ones that will come.
function RowsSkeleton() {
  return (
    <div className="surface grid gap-3 p-4">
      {[0, 1, 2, 3, 4].map((row) => (
        <Skeleton key={row} className="h-10" />
      ))}
    </div>
  )
}

/**
 * `/precons`: every precon deck of the server with the game's check of it (the whole deck runs, some cards are played
 * by hand, or the game cannot take it), filters by name, set, commander and check, the details of a deck and a Play
 * button that starts a game with it against bots or friends (`QuickPlayDialog`). The page fits the window under the header; only the list
 * scrolls.
 */
export function PreconsPage({
  api = preconsApi,
  games = sharedApi,
  favouritesApi: favouritesSource = favouritesApi,
  decks = decksApi,
  opened,
}: PreconsPageProps) {
  usePageTitle('Precons')
  useFitList()
  const list = usePrecons(api)
  const quick = useQuickPlay({ games, precons: api })
  const deckOf = (precon: PreconListItem) => ({
    id: `precon:${precon.code}`,
    name: precon.name,
    format: precon.format,
  })
  const play = (precon: PreconListItem, opener: HTMLElement | null): void =>
    quick.start(deckOf(precon), opener)
  const signedIn = useAuth((state) => state.status === 'signed-in')
  const favourites = useFavourites(favouritesSource, signedIn)
  const [filters, setFilters] = useState<Filters>(NO_FILTERS)
  const [chosenSort, setSort] = usePreconSort()
  // A guest has no favorites, so a kept "Favorites first" lists the newest first until the player signs in.
  const sort = chosenSort === 'favorites' && !signedIn ? 'newest' : chosenSort
  const [details, setDetails] = useState<Details | null>(null)
  const detail = usePreconDetail(api, details?.precon.code ?? null)

  const precons = useMemo(() => (list.state.status === 'ready' ? list.state.precons : []), [list.state])
  const sets = useMemo(() => setOptions(precons), [precons])
  const rows = useMemo(
    () => sortPrecons(filterPrecons(precons, filters), sort, favourites.codes),
    [precons, filters, sort, favourites.codes],
  )

  const navigate = useNavigate()
  const [change, setChange] = useState<{ pending: boolean; problem: string | null }>(UNCHANGED)
  const [asked, setAsked] = useState(opened)
  const wanted = asked === undefined ? undefined : precons.find((precon) => precon.code === asked)
  if (wanted !== undefined) {
    setAsked(undefined)
    setDetails({ precon: wanted, opener: null, open: true })
  }

  async function changeCards({ precon }: Details): Promise<void> {
    if (!signedIn) {
      await navigate({ to: '/login', search: { next: `/precons?deck=${encodeURIComponent(precon.code)}` } })
      return
    }
    if (change.pending || detail.state.status !== 'ready') return
    setChange({ pending: true, problem: null })
    try {
      const deck = await decks.create(deckOfPrecon(detail.state.view))
      await navigate({ to: '/decks/$deckId', params: { deckId: deck.id } })
    } catch (error) {
      setChange({ pending: false, problem: describeDeckError(error) })
    }
  }

  const openDetails = (precon: PreconListItem, opener: HTMLElement | null): void => {
    setChange(UNCHANGED)
    setDetails({ precon, opener, open: true })
  }

  let body = null
  if (list.state.status === 'loading') {
    body = (
      <Loading label="Loading the precons…">
        <RowsSkeleton />
      </Loading>
    )
  } else if (list.state.status === 'failed') {
    body = isUnavailable(list.state.error) ? (
      <EmptyState icon={LayersIcon} title="No card data on this server">
        This server has no card database, so it has no precons. Ask whoever runs it to load the cards.
      </EmptyState>
    ) : null
  } else if (precons.length === 0) {
    body = (
      <EmptyState icon={LayersIcon} title="No precons loaded">
        This server has no precon decks yet. Ask whoever runs it to load them.
      </EmptyState>
    )
  } else if (rows.length === 0) {
    body = (
      <EmptyState
        title="No precons match"
        action={
          <Button type="button" variant="outline" onClick={() => setFilters(NO_FILTERS)}>
            Clear filters
          </Button>
        }
      >
        Change the search or a filter to see the other precons.
      </EmptyState>
    )
  } else {
    body = (
      <div
        role="region"
        aria-labelledby="precons-title"
        tabIndex={0}
        className="surface min-h-0 overflow-y-auto overscroll-contain"
      >
        <PreconRows
          rows={rows}
          label={PRECON_SORT_CAPTION[sort]}
          onDetails={openDetails}
          onPlay={play}
          onChoose={(precon, opener) => quick.play(deckOf(precon), opener)}
          atOnce={quick.atOnce}
          starting={quick.starting?.replace(/^precon:/, '') ?? null}
          favourites={signedIn ? favourites : undefined}
        />
      </div>
    )
  }

  return (
    <PageShell width="wide" className="flex min-h-0 flex-1 flex-col gap-4 sm:py-6">
      <header className="grid gap-1">
        <div className="flex flex-wrap items-baseline gap-x-3">
          <h1 id="precons-title" className="text-2xl font-semibold tracking-tight">
            Precons
          </h1>
          {/* A status that is always in the page, so a change of its words is announced. */}
          <p role="status" className="text-sm text-muted-foreground">
            {list.state.status === 'ready' ? countLine(rows.length, precons.length) : ''}
          </p>
        </div>
        <p className="text-base text-muted-foreground max-sm:hidden">
          Ready-made decks. Pick one and play: nothing to import, and the check says which cards the game
          plays by hand.
        </p>
      </header>

      {list.state.status === 'failed' && !isUnavailable(list.state.error) ? (
        <Alert variant="destructive">
          <CircleAlertIcon aria-hidden="true" />
          <AlertTitle>Could not load the precons</AlertTitle>
          <AlertDescription>{describePreconError(list.state.error)}</AlertDescription>
          <div className="col-start-2 mt-2">
            <Button type="button" onClick={list.reload}>
              Retry
            </Button>
          </div>
        </Alert>
      ) : null}

      {favourites.problem === null ? null : (
        <Alert variant="destructive" data-slot="favourite-problem">
          <CircleAlertIcon aria-hidden="true" />
          <AlertDescription>{favourites.problem}</AlertDescription>
          <div className="col-start-2 mt-2">
            <Button type="button" variant="outline" size="sm" onClick={favourites.clearProblem}>
              Dismiss
            </Button>
          </div>
        </Alert>
      )}

      {list.state.status === 'ready' && precons.length > 0 ? (
        <PreconFilters
          filters={filters}
          sets={sets}
          onChange={setFilters}
          sort={sort}
          onSort={setSort}
          signedIn={signedIn}
        />
      ) : null}

      <div className="flex min-h-0 flex-col">{body}</div>

      {details === null ? null : (
        <PreconDialog
          key={details.precon.code}
          precon={details.precon}
          open={details.open}
          detail={detail.state}
          onRetry={detail.reload}
          onCancel={() => setDetails((was) => (was === null ? null : { ...was, open: false }))}
          onClosed={() => setDetails(null)}
          returnFocus={() => (details.opener?.isConnected === true ? details.opener : null)}
          onPlay={() => {
            setDetails((was) => (was === null ? null : { ...was, open: false }))
            play(details.precon, details.opener)
          }}
          onChange={() => void changeCards(details)}
          guest={!signedIn}
          changing={change.pending}
          changeProblem={change.problem}
        />
      )}

      {quick.dialog}
    </PageShell>
  )
}
