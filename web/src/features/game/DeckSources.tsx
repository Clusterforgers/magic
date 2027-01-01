import { Link } from '@tanstack/react-router'
import { LibraryIcon, UploadIcon } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { Button, buttonVariants } from '@/components/ui/button'
import { useDecks } from '@/features/create/useDecks'
import type { GroupLike } from '@/features/decks/groups/grouping'
import { useDeckList } from '@/features/decks/useDeckList'
import { lazyPart } from '@/features/table/lazyPart'
import type { GameFormat } from '@/lib/houseRules'
import type { DecksApi } from '@/net/decks'
import type { SeatDeck } from '@/protocol/generated'
import { entryOfBuiltIn, entryOfDeck, entryOfPrecon, fitsFormat, markedId } from './deckEntries'
import type { DeckEntry, SortKey } from './deckEntries'
import { DeckList } from './DeckList'
import type { ListState } from './DeckList'
import type { DeckChoice } from './useDeckChoice'
import type { LobbyApi } from './useLobbyControls'
import type { PreconChoices } from './usePreconChoices'

// Few import in a lobby, so the dialog's code comes with the first press.
const IMPORT = lazyPart(() => import('@/features/decks/ImportDialog').then((module) => module.ImportDialog))

/** What every source of decks takes from the chooser. */
interface SourceProps {
  format: GameFormat
  current: SeatDeck | null | undefined
  choice: DeckChoice
  selectedId: string | null
  /** This source's tab is the one shown: only that list selects a deck by itself. */
  active: boolean
  pictures(id: string): DeckEntry['pictures']
  /** The order of the rows, for every list. */
  sort: SortKey
  /** Whether the order may put the starred precons first: only a signed-in player has stars. */
  favoritesSort: boolean
  onSort(sort: SortKey): void
  onSelect(entry: DeckEntry): void
  /** Drops the selection, which a search or filter hid and no row stands in for. */
  onClear(): void
  onActivate(entry: DeckEntry): void
  onChoose(entry: DeckEntry): void
}

function Note({ slot, children }: { slot: string; children: ReactNode }) {
  return (
    <p data-slot={slot} className="text-sm text-muted-foreground">
      {children}
    </p>
  )
}

function List({
  label,
  state,
  entries,
  retry,
  empty,
  note,
  colours = false,
  groups,
  ...source
}: Omit<SourceProps, 'format'> & {
  groups?: readonly GroupLike[]
  label: string
  state: ListState
  entries: readonly DeckEntry[]
  retry(): void
  empty?: ReactNode
  note?: ReactNode
  colours?: boolean
}) {
  const chosenId = markedId(entries, source.current, source.choice.chosenId)
  return (
    <DeckList
      label={label}
      state={state}
      empty={empty}
      note={note}
      selectedId={source.selectedId}
      chosenId={chosenId}
      pendingId={source.choice.pending?.id ?? null}
      colours={colours}
      pictures={source.pictures}
      sort={source.sort}
      favoritesSort={source.favoritesSort}
      onSort={source.onSort}
      onSelect={source.onSelect}
      onClear={source.onClear}
      onActivate={source.onActivate}
      onChoose={source.onChoose}
      onRetry={retry}
      autoSelect={source.active}
      groups={groups}
    />
  )
}

/** The built-in decks: Normal decks the whole game runs, listed by name since they carry no card data. */
export function BuiltInSource({ api, ...source }: SourceProps & { api: Pick<LobbyApi, 'listDecks'> }) {
  const { state, reload } = useDecks(api)
  const entries = useMemo(() => (state.status === 'ready' ? state.decks.map(entryOfBuiltIn) : []), [state])
  if (source.format !== 'normal') {
    return (
      <Note slot="decks-wrong-format">The built-in decks are Normal decks. This is a Commander game.</Note>
    )
  }
  const list: ListState =
    state.status === 'ready'
      ? { status: 'ready', entries }
      : state.status === 'failed'
        ? { status: 'failed', message: state.message }
        : { status: 'loading' }
  return <List label="Built-in decks" state={list} entries={entries} retry={reload} {...source} />
}

/** The precons as the chooser holds them, for the list of favourites and the Precons tab. */
interface PreconList {
  state: PreconChoices
  reload(): void
}

/** The signed-in account's decks that the game's format takes, and the precons it starred; an imported one is taken. */
export function OwnSource({
  decks,
  precons,
  favourites,
  groups,
  onNone,
  ...source
}: SourceProps & {
  decks: DecksApi
  precons: PreconList
  favourites: ReadonlySet<string>
  /** The account's deck groups, which the list shows its decks in. */
  groups?: readonly GroupLike[]
  /** Told once that the account has no deck at all to take here. */
  onNone?(): void
}) {
  const { state, reload } = useDeckList(decks)
  const [importing, setImporting] = useState(false)
  const commander = source.format === 'commander'
  const starred = useMemo(
    () =>
      precons.state.status === 'ready'
        ? precons.state.precons.filter((precon) => favourites.has(precon.code))
        : [],
    [precons.state, favourites],
  )
  const entries = useMemo(
    () =>
      state.status === 'ready'
        ? [
            ...state.decks.filter((deck) => fitsFormat(deck, commander)).map(entryOfDeck),
            ...starred
              .filter((precon) => fitsFormat(precon, commander))
              .map((precon) => entryOfPrecon(precon, true)),
          ]
        : [],
    [state, starred, commander],
  )
  const none = state.status === 'ready' && state.decks.length === 0 && favourites.size === 0
  useEffect(() => {
    if (none) onNone?.()
  }, [none, onNone])
  if (state.status === 'unavailable') return null
  const total = state.status === 'ready' ? state.decks.length + starred.length : 0
  const list: ListState =
    state.status === 'ready'
      ? { status: 'ready', entries }
      : state.status === 'failed'
        ? { status: 'failed', message: state.message }
        : { status: 'loading' }
  const hidden = total - entries.length
  const importButton = (
    <Button
      type="button"
      variant="outline"
      size="sm"
      disabled={source.choice.pending !== null}
      onClick={() => setImporting(true)}
    >
      <UploadIcon aria-hidden="true" />
      Import a deck
    </Button>
  )
  return (
    <>
      {importing ? (
        <IMPORT.Part
          api={decks}
          onSaved={(deck) => {
            reload()
            source.choice.choose({ id: deck.id, name: deck.name })
          }}
          onClosed={() => setImporting(false)}
        />
      ) : null}
      <List
        label="Your decks"
        state={list}
        entries={entries}
        retry={reload}
        groups={groups}
        colours={entries.some((entry) => entry.identity !== null)}
        empty={
          total === 0 ? (
            <EmptyState
              icon={LibraryIcon}
              as="h3"
              title="You have no saved decks yet"
              action={
                <div className="flex flex-wrap justify-center gap-2">
                  {importButton}
                  <Link
                    to="/decks"
                    target="_blank"
                    className={buttonVariants({ variant: 'ghost', size: 'sm' })}
                  >
                    Build a deck
                  </Link>
                </div>
              }
            >
              Import a list and play it here at once. The precons are one tab away.
            </EmptyState>
          ) : (
            <div className="grid justify-items-start gap-2">
              <Note slot="decks-none-fit">
                None of your decks is a {commander ? 'Commander deck' : 'Normal-format deck'}.
              </Note>
              {importButton}
            </div>
          )
        }
        note={
          <>
            {total > 0 ? <div>{importButton}</div> : null}
            {hidden > 0 && entries.length > 0 ? (
              <Note slot="decks-hidden">
                {hidden} {hidden === 1 ? 'deck is' : 'decks are'} in other formats and not shown.
              </Note>
            ) : null}
            {favourites.size > 0 && precons.state.status === 'failed' ? (
              <Note slot="favourites-failed">
                Your favourite precons could not be loaded.{' '}
                <button type="button" className="underline underline-offset-3" onClick={precons.reload}>
                  Try again
                </button>
              </Note>
            ) : null}
          </>
        }
        {...source}
      />
    </>
  )
}

/** The precons that the game's format takes. */
export function PreconSource({
  precons: { state, reload },
  favourites,
  ...source
}: SourceProps & { precons: PreconList; favourites: ReadonlySet<string> }) {
  const commander = source.format === 'commander'
  const entries = useMemo(
    () =>
      state.status === 'ready'
        ? state.precons
            .filter((precon) => fitsFormat(precon, commander))
            .map((precon) => entryOfPrecon(precon, favourites.has(precon.code)))
        : [],
    [state, commander, favourites],
  )
  const list: ListState =
    state.status === 'ready'
      ? { status: 'ready', entries }
      : state.status === 'failed'
        ? { status: 'failed', message: state.message }
        : { status: 'loading' }
  return (
    <List
      label="Precons"
      state={list}
      entries={entries}
      retry={reload}
      empty={<Note slot="decks-none-fit">No precon fits a {commander ? 'Commander' : 'Normal'} game.</Note>}
      {...source}
    />
  )
}
