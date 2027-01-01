import { Link } from '@tanstack/react-router'
import { CircleAlertIcon, EyeIcon } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { anchor } from '@/features/learn/anchors'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { cn } from '@/lib/utils'
import { useAuth } from '@/features/auth/context'
import { useDebouncedValue } from '@/hooks/useDebouncedValue'
import { useMediaQuery } from '@/hooks/useMediaQuery'
import type { GameFormat } from '@/lib/houseRules'
import type { DecksApi } from '@/net/decks'
import { useDeckGroups } from '@/features/decks/groups/useDeckGroups'
import { deckGroupsApi as sharedGroups } from '@/net/deckGroups'
import type { DeckGroupsApi } from '@/net/deckGroups'
import { favouritesApi as sharedFavourites } from '@/net/favourites'
import type { FavouritesApi } from '@/net/favourites'
import type { PreconsApi } from '@/net/precons'
import { LegalityWarning } from '@/features/decks/LegalityWarning'
import { useFavourites } from '@/features/precons/useFavourites'
import type { SeatDeck } from '@/protocol/generated'
import { markedId } from './deckEntries'
import type { DeckEntry } from './deckEntries'
import { deckFormat, deckWords, issueWords, NO_ISSUES } from './deckWords'
import { DeckPane } from './DeckPane'
import { usePreconChoices } from './usePreconChoices'
import { isRandomId } from './randomDeck'
import { RandomDeckChoice } from './RandomDeckChoice'
import { useDeckSort } from './deckSort'
import { BuiltInSource, OwnSource, PreconSource } from './DeckSources'
import type { DeckChoice } from './useDeckChoice'
import { useDeckDetails } from './useDeckDetail'
import type { LobbyApi } from './useLobbyControls'
import { useVerdicts } from './useVerdicts'

/** The width from which the preview sits beside the list; below it opens as a dialog. */
export const WIDE_QUERY = '(min-width: 1000px)'

/** How long a selection rests before the deck's cards and its verdict are asked for. */
const REST_MS = 200

/** What the chooser asks of the page. */
export interface DeckChooserProps {
  /** The built-in decks come from here. */
  api: Pick<LobbyApi, 'listDecks'>
  /** The signed-in account's decks come from here, and every deck's cards and verdict at the table. */
  decks: DecksApi
  /** The precons and their cards come from here. */
  precons: Pick<PreconsApi, 'list' | 'get'>
  /** The game the decks are judged for. */
  game: string
  /** The format of the game: it decides which decks can be taken at all. */
  format: GameFormat
  /** A signed-in visitor has stored decks to choose among; a guest has the built-in decks and the precons. */
  signedIn: boolean
  /** The deck the roster shows for this seat: null for none, undefined while no roster has said. */
  current: SeatDeck | null | undefined
  /** This seat pressed Ready, so its deck cannot change. */
  ready: boolean
  /** Some request of the lobby is out, so nothing else can be sent. */
  busy: boolean
  choice: DeckChoice
  /** Told which deck is selected but not chosen, for the Ready button's words. */
  onPreview?(previewing: { name: string } | null): void
  /** The account's favourite precons come from here. */
  favouritesApi?: FavouritesApi
  /** The account's deck groups come from here. */
  deckGroupsApi?: DeckGroupsApi
}

type Kind = 'builtin' | 'own' | 'precons'

/** The kinds of deck a game of this format and this visitor can choose among, in the order of the tabs. */
function deckKinds(format: GameFormat, signedIn: boolean): { kind: Kind; label: string }[] {
  return [
    ...(signedIn ? [{ kind: 'own' as const, label: 'Your decks' }] : []),
    ...(format === 'normal' ? [{ kind: 'builtin' as const, label: 'Built-in' }] : []),
    { kind: 'precons' as const, label: 'Precons' },
  ]
}

/**
 * The player's own deck: what the table is told of it and, until the seat is ready, the decks to choose among in tabs
 * (the account's stored decks, built-in decks in Normal games, precons). Each tab is a list and the preview of the
 * selected deck beside it (a dialog under 1000 px): its commanders, legality at this table, support summary, mana
 * curve and every card. A press on a row takes the deck; the arrow keys only select it, and "Use this deck" or Enter
 * takes that one. A deck that breaks the table's
 * rules is taken with a warning, listed under the seat's deck. The choice shows at once with a spinner; a refusal puts
 * the old choice back and says why. Under 1000 px a deck taken here folds the list away behind Change deck.
 */
export function DeckChooser({
  api,
  decks,
  precons,
  game,
  format,
  signedIn,
  current,
  ready,
  busy,
  choice,
  onPreview,
  favouritesApi = sharedFavourites,
  deckGroupsApi = sharedGroups,
}: DeckChooserProps) {
  const { problem } = choice
  const canSignIn = useAuth((state) => state.status === 'signed-out')
  const back = `/game/${encodeURIComponent(game)}`
  const kinds = deckKinds(format, signedIn)
  const first = kinds[0]?.kind ?? 'precons'
  const [tab, setTab] = useState<Kind>(first)
  // Until a tab was pressed, an account without a deck starts at the decks that come with the game.
  const pressed = useRef(false)
  const second = kinds[1]?.kind ?? first
  const open = useCallback((kind: Kind) => {
    setTab(kind)
    setSelected(null)
    setOpened((before) => new Set(before).add(kind))
  }, [])
  const startElsewhere = useCallback(() => {
    if (!pressed.current) open(second)
  }, [open, second])
  // A list is fetched when its tab is first opened, then kept.
  const [opened, setOpened] = useState<ReadonlySet<Kind>>(new Set([first]))
  const shown = kinds.some((entry) => entry.kind === tab) ? tab : first
  const [sort, setSort] = useDeckSort()
  const favourites = useFavourites(favouritesApi, signedIn)
  const deckGroups = useDeckGroups(deckGroupsApi, signedIn)
  // The precons are read once for the Precons tab and for the stars of the account's own list.
  const preconState = usePreconChoices(precons, opened.has('precons') || favourites.codes.size > 0)
  const [selected, setSelected] = useState<DeckEntry | null>(null)
  const [sheet, setSheet] = useState(false)
  const wide = useMediaQuery(WIDE_QUERY, true)
  const root = useRef<HTMLElement>(null)
  const watching = wide || sheet || ready
  // On a phone the list folds once the player took a deck here, so the lobby ends under it; Change deck opens it again.
  const settled = choice.pending === null ? choice.chosenId : null
  const [unfolded, setUnfolded] = useState<string | null>(null)
  const folded = !wide && !ready && current != null && settled !== null && unfolded !== settled
  const restedId = useDebouncedValue(selected?.id ?? null, REST_MS)
  const rested = watching && selected !== null && selected.id === restedId ? selected : null
  const details = useDeckDetails(decks, precons, rested)
  // The seat's own deck is checked too when it breaks the table's rules, so the warning under it can list why.
  // A drawn deck is hidden until the start, so the server has no check of it to show.
  const warnedId =
    current != null && current.warnings > 0 && !isRandomId(choice.chosenId) ? choice.chosenId : null
  const verdicts = useVerdicts(decks, game, [
    ...(rested === null || rested.kind === 'builtin' ? [] : [rested.id]),
    ...(warnedId === null ? [] : [warnedId]),
  ])
  const warned = warnedId === null ? undefined : verdicts.of.get(warnedId)
  const warning = warned?.status === 'ready' ? warned.verdict.warning : null
  const select = useCallback((entry: DeckEntry) => setSelected(entry), [])
  const clear = useCallback(() => setSelected(null), [])
  const take = (entry: DeckEntry): void => {
    if (entry.id !== choice.pending?.id) choice.choose({ id: entry.id, name: entry.name })
    setSheet(false)
  }
  // After a reload the seat's deck is known by name and format only, as in the list.
  const taken = selected !== null && selected.id === (choice.chosenId ?? markedId([selected], current, null))
  const pane = (locked: boolean) => (
    <DeckPane
      entry={selected}
      detail={details.of(selected)}
      verdict={selected === null ? undefined : verdicts.of.get(selected.id)}
      format={format}
      chosen={locked || taken}
      pending={selected !== null && choice.pending?.id === selected.id}
      waiting={busy}
      onUse={take}
      onRetryDetail={details.retry}
      onRetryVerdict={verdicts.retry}
      favourites={signedIn ? favourites : undefined}
    />
  )
  // The row that was pressed is gone with the list: the focus and the window go to what is left of it.
  const title = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (!folded) return
    title.current?.focus({ preventScroll: true })
    title.current?.scrollIntoView?.({ block: 'nearest' })
  }, [folded])
  const known = selected !== null && current != null && selected.name === current.name
  // Where no preview stands beside the list, the first row was selected unseen and the words would name a stranger.
  const previewName = selected === null || known || ready || !watching ? null : selected.name
  useEffect(() => {
    onPreview?.(previewName === null ? null : { name: previewName })
  }, [onPreview, previewName])
  const source = {
    game,
    format,
    current,
    busy,
    choice,
    selectedId: selected?.id ?? null,
    pictures: (id: string) => details.known(id)?.commanders ?? [],
    // A guest has no stars, so a kept "Favorites first" lists in the default order.
    sort: sort === 'favorites' && !signedIn ? 'default' : sort,
    favoritesSort: signedIn,
    onSort: setSort,
    onSelect: select,
    onClear: clear,
    // A press takes the deck; one on the deck already taken shows its cards where they are not beside the list.
    onActivate: (entry: DeckEntry) => {
      if (choice.pending === null && entry.id === choice.chosenId) setSheet(!wide)
      else take(entry)
    },
    onChoose: take,
  }
  // On a phone the draw stands beside the heading while the seat has no deck, which saves the list a row.
  const beside = !wide && !ready && current === null
  const random = (
    <RandomDeckChoice
      signedIn={signedIn}
      groups={deckGroups.groups}
      current={choice.pending?.id ?? choice.chosenId}
      disabled={busy}
      onChoose={(pick) => choice.choose(pick)}
    />
  )
  return (
    <section
      ref={root}
      aria-labelledby="deck-title"
      data-slot="deck-chooser"
      {...anchor('lobby.chooser')}
      className="flex min-h-0 flex-1 flex-col gap-3 lg:[@media(max-height:700px)]:gap-2"
    >
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <div className="grid min-w-0 gap-1 lg:[@media(max-height:700px)]:flex lg:[@media(max-height:700px)]:flex-wrap lg:[@media(max-height:700px)]:items-baseline lg:[@media(max-height:700px)]:gap-x-3">
          <h2 id="deck-title" ref={title} tabIndex={-1} className="text-lg font-semibold outline-none">
            Your deck
          </h2>
          <p data-slot="deck-current" className="text-sm [overflow-wrap:anywhere]">
            {current === undefined ? null : current === null ? 'No deck yet.' : deckWords(current)}
          </p>
          {current == null || current.warnings === 0 ? null : (
            <LegalityWarning
              slot="seat-deck-warning"
              low
              format={deckFormat(format)}
              issues={warning?.issues ?? current.warnings}
              lines={warning?.reasons.map((text, index) => ({ key: `${index}:${text}`, text }))}
            />
          )}
        </div>
        {beside ? (
          random
        ) : ready || current == null ? null : wide ? (
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => root.current?.querySelector<HTMLElement>('[role="option"][tabindex="0"]')?.focus()}
          >
            Change
          </Button>
        ) : (
          <div className="flex gap-2">
            {folded ? (
              <Button type="button" variant="outline" size="sm" onClick={() => setUnfolded(settled)}>
                Change deck
              </Button>
            ) : null}
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={!known}
              onClick={() => setSheet(true)}
            >
              <EyeIcon aria-hidden="true" />
              View deck
            </Button>
          </div>
        )}
      </div>
      {ready ? (
        <>
          <p data-slot="deck-locked" className="text-sm text-muted-foreground">
            Your deck is locked while you are ready. Press Not ready to change it.
          </p>
          {wide && known ? (
            <div className="min-h-0 flex-1 overflow-y-auto" data-slot="deck-pane">
              {pane(true)}
            </div>
          ) : null}
        </>
      ) : (
        <>
          {beside ? null : <div className={folded ? 'hidden' : 'contents'}>{random}</div>}
          <div className="grid min-h-0 flex-1 gap-4 min-[1000px]:grid-rows-[minmax(0,1fr)] min-[1000px]:grid-cols-[minmax(14rem,18rem)_minmax(0,1fr)] min-[1280px]:grid-cols-[minmax(16rem,20rem)_minmax(0,1fr)]">
            <Tabs
              value={shown}
              onValueChange={(value) => {
                const next = kinds.find((entry) => entry.kind === value)
                if (next === undefined) return
                pressed.current = true
                open(next.kind)
              }}
              className={cn('min-h-0 flex-col gap-3', folded ? 'hidden' : 'flex')}
            >
              <TabsList aria-label="Kinds of deck" className="max-w-full">
                {kinds.map((entry) => (
                  <TabsTrigger key={entry.kind} value={entry.kind}>
                    {entry.label}
                  </TabsTrigger>
                ))}
              </TabsList>
              {signedIn || !canSignIn ? null : (
                <p data-slot="own-deck" className="text-sm text-muted-foreground">
                  Your own deck?{' '}
                  <Link to="/login" search={{ next: back }} className="underline underline-offset-3">
                    Sign in
                  </Link>{' '}
                  or{' '}
                  <Link to="/register" search={{ next: back }} className="underline underline-offset-3">
                    register
                  </Link>
                  , your seat stays yours.
                </p>
              )}
              {kinds.map((entry) => (
                <TabsContent
                  key={entry.kind}
                  value={entry.kind}
                  keepMounted
                  className="flex min-h-0 flex-1 flex-col outline-none"
                >
                  {!opened.has(entry.kind) ? null : entry.kind === 'builtin' ? (
                    <BuiltInSource api={api} active={shown === entry.kind} {...source} />
                  ) : entry.kind === 'own' ? (
                    <OwnSource
                      decks={decks}
                      precons={preconState}
                      favourites={favourites.codes}
                      groups={deckGroups.groups}
                      onNone={startElsewhere}
                      active={shown === entry.kind}
                      {...source}
                    />
                  ) : (
                    <PreconSource
                      precons={preconState}
                      favourites={favourites.codes}
                      active={shown === entry.kind}
                      {...source}
                    />
                  )}
                </TabsContent>
              ))}
            </Tabs>
            {wide ? (
              <div
                data-slot="deck-pane"
                // As high as what it shows (at least 18 rem, at most the room above the Ready bar), not stretched to the list beside it.
                className="surface min-h-72 max-h-full min-w-0 self-start overflow-y-auto overscroll-contain p-4"
              >
                {pane(false)}
              </div>
            ) : (
              <Dialog open={sheet} onOpenChange={setSheet}>
                <DialogContent data-slot="deck-sheet" className="max-w-xl p-4 sm:p-6">
                  <DialogTitle className="sr-only">Deck preview</DialogTitle>
                  <DialogDescription className="sr-only">
                    The deck's cards, how far the game plays them and whether this table takes it.
                  </DialogDescription>
                  {pane(false)}
                </DialogContent>
              </Dialog>
            )}
          </div>
        </>
      )}
      <p
        data-slot="deck-note"
        aria-live="polite"
        aria-atomic="true"
        // On a phone the deck's name stands right above it.
        className={cn('text-sm text-muted-foreground empty:hidden', !wide && 'sr-only')}
      >
        {choice.note}
      </p>
      {favourites.problem === null ? null : (
        <Alert variant="destructive" data-slot="favourite-problem">
          <CircleAlertIcon aria-hidden="true" />
          <AlertDescription className="flex flex-wrap items-center gap-2 text-foreground">
            <span className="[overflow-wrap:anywhere]">{favourites.problem}</span>
            <Button type="button" variant="outline" size="sm" onClick={favourites.clearProblem}>
              Dismiss
            </Button>
          </AlertDescription>
        </Alert>
      )}
      {problem === null ? null : (
        <Alert variant="destructive" data-slot="deck-problem" data-blocked={problem.blocked || undefined}>
          <CircleAlertIcon aria-hidden="true" />
          <AlertDescription className="grid gap-2 text-foreground">
            <span className="[overflow-wrap:anywhere]">{problem.words}</span>
            {problem.blocked ? (
              problem.issues.length === 0 ? (
                <span>{NO_ISSUES}</span>
              ) : (
                <ul aria-label="What breaks the rules" className="list-disc pl-4">
                  {problem.issues.map((issue, index) => (
                    <li
                      key={`${issue.code}-${issue.oracle_id ?? ''}-${index}`}
                      className="[overflow-wrap:anywhere]"
                    >
                      {issueWords(issue)}
                    </li>
                  ))}
                </ul>
              )
            ) : null}
          </AlertDescription>
        </Alert>
      )}
    </section>
  )
}
