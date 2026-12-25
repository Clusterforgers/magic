import { Link, useNavigate } from '@tanstack/react-router'
import {
  FolderPlusIcon,
  ListChecksIcon,
  CircleAlertIcon,
  LibraryIcon,
  PlusIcon,
  TriangleAlertIcon,
  UploadIcon,
} from 'lucide-react'
import { useCallback, useMemo, useRef, useState } from 'react'
import { anchor } from '@/features/learn/anchors'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button, buttonVariants } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { Input } from '@/components/ui/input'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { useQuickPlay } from '@/features/quickplay/useQuickPlay'
import { deckGroupsApi as sharedGroups } from '@/net/deckGroups'
import type { DeckGroupsApi } from '@/net/deckGroups'
import { cn } from '@/lib/utils'
import type { DecksApi } from '@/net/decks'
import type { DeckGroupView, DeckListItem, DeckView } from '@/protocol/generated'
import { DeckRow } from './DeckRow'
import { DECK_ORDERS, FIND_FROM_DECKS, findDecks } from './findDecks'
import type { DeckOrder } from './findDecks'
import { DeleteDeckDialog } from './DeleteDeckDialog'
import { GroupedDecks } from './groups/GroupedDecks'
import { GroupNameDialog } from './groups/GroupNameDialog'
import { membership, PRESET_GROUPS } from './groups/grouping'
import { useDeckGroups } from './groups/useDeckGroups'
import { ImportDialog } from './ImportDialog'
import { NewDeckDialog } from './NewDeckDialog'
import { useDeckList } from './useDeckList'

type Overlay =
  | { key: number; kind: 'new' }
  | { key: number; kind: 'import' }
  | { key: number; kind: 'delete'; deck: DeckListItem }
  | { key: number; kind: 'group'; group?: DeckGroupView; deck?: DeckListItem }

const NO_DECKS: DeckListItem[] = []

// The shape of the list while it loads: rows like the ones that will come.
function RowsSkeleton() {
  return (
    <div className="grid gap-2">
      {[0, 1, 2].map((row) => (
        <Skeleton key={row} className="h-20 rounded-xl" />
      ))}
    </div>
  )
}

interface DeckLibraryProps {
  api: DecksApi
  clock: () => number
  /** The deck groups; the shared client by default. */
  groupsApi?: DeckGroupsApi
}

/**
 * The signed-in user's decks: the list with each deck's check state, and New deck, Import and Delete. From the `sm`
 * breakpoint up the page is as tall as the window under the header and the list scrolls inside its own region.
 */
export function DeckLibrary({ api, clock, groupsApi = sharedGroups }: DeckLibraryProps) {
  const { state, reload } = useDeckList(api)
  // Beside the decks, not after them; a server without decks or a failed list asks for no groups.
  const groups = useDeckGroups(groupsApi, state.status === 'loading' || state.status === 'ready')
  const [overlay, setOverlay] = useState<Overlay | null>(null)
  const [announcement, setAnnouncement] = useState('')
  const opened = useRef(0)
  const titleRef = useRef<HTMLHeadingElement>(null)
  const headingNext = useRef(false)
  const navigate = useNavigate()

  const open = useCallback(
    (
      next:
        | { kind: 'new' }
        | { kind: 'import' }
        | { kind: 'delete'; deck: DeckListItem }
        | { kind: 'group'; group?: DeckGroupView; deck?: DeckListItem },
    ): void => {
      opened.current += 1
      setOverlay({ ...next, key: opened.current })
    },
    [],
  )
  // Stable, so the memoised rows draw again only when their deck changes.
  const quick = useQuickPlay({ decks: api })
  const { play, start } = quick
  const askPlay = useCallback(
    (target: DeckListItem, opener: HTMLElement) =>
      start({ id: target.id, name: target.name, format: target.format }, opener),
    [start],
  )
  const askOpponents = useCallback(
    (target: DeckListItem, opener: HTMLElement) =>
      play({ id: target.id, name: target.name, format: target.format }, opener),
    [play],
  )
  const askDelete = useCallback((target: DeckListItem) => open({ kind: 'delete', deck: target }), [open])
  const { addDeck, removeDeck } = groups
  const groupList = groups.groups
  const memberships = useMemo(() => membership(groupList), [groupList])
  const toggleGroup = useCallback(
    (deck: DeckListItem, group: string, member: boolean) => {
      const name = groupList.find((entry) => entry.id === group)?.name ?? 'the group'
      if (member) addDeck(deck.id, group)
      else removeDeck(deck.id, group)
      setAnnouncement(member ? `Added “${deck.name}” to ${name}.` : `Removed “${deck.name}” from ${name}.`)
    },
    [addDeck, removeDeck, groupList],
  )
  const askNewGroup = useCallback((deck: DeckListItem) => open({ kind: 'group', deck }), [open])
  // A dialog that finishes closing after another one opened must not take the new one down with it.
  const closed = (key: number): void => {
    setOverlay((current) => (current?.key === key ? null : current))
    // The row that had the focus is gone; the page heading is where the list begins. The dialog hands the focus back
    // first, so the heading takes it once the dialog has closed.
    if (headingNext.current) {
      headingNext.current = false
      titleRef.current?.focus()
    }
  }

  // A new or imported deck opens in the builder, where its cards and its check are.
  const saved = (deck: DeckView): void => {
    void navigate({ to: '/decks/$deckId', params: { deckId: deck.id } })
  }
  const deleted = (deck: DeckListItem): void => {
    setAnnouncement(`Deleted “${deck.name}”.`)
    headingNext.current = true
    reload()
  }

  const decks = state.status === 'ready' ? state.decks : NO_DECKS
  const none = state.status === 'ready' && decks.length === 0 && groupList.length === 0
  // The ages are counted to the moment the list arrived, so a row has no reason to draw again until the next load.
  const [aged, setAged] = useState(() => ({ decks, now: clock() }))
  if (aged.decks !== decks) setAged({ decks, now: clock() })
  const now = aged.decks === decks ? aged.now : clock()
  const findable = decks.length >= FIND_FROM_DECKS
  const [typed, setTyped] = useState('')
  const [order, setOrder] = useState<DeckOrder>('saved')
  // A search only counts while its field is in the page.
  const query = findable ? typed : ''
  const searching = query.trim() !== ''
  const found = useMemo(
    () => findDecks(decks, query, findable ? order : 'saved'),
    [decks, query, findable, order],
  )
  const importAction = (
    <Button
      type="button"
      aria-haspopup="dialog"
      {...anchor('decks.import')}
      onClick={() => open({ kind: 'import' })}
    >
      <UploadIcon aria-hidden="true" />
      Import deck
    </Button>
  )
  const newAction = (
    <Button
      type="button"
      variant="outline"
      aria-haspopup="dialog"
      {...anchor('decks.new')}
      onClick={() => open({ kind: 'new' })}
    >
      <PlusIcon aria-hidden="true" />
      New deck
    </Button>
  )

  return (
    // As high as the window under the header, and never too low for a few rows of decks: a short window scrolls the page.
    <PageShell width="wide" className="sm:flex sm:h-[calc(100dvh-3.5rem-1px)] sm:min-h-128 sm:flex-col">
      <section
        aria-labelledby="decks-title"
        className="flex min-h-0 flex-1 flex-col gap-4"
        {...anchor('decks.page')}
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          {/* The count comes with the list, on the title's own line, so nothing makes room for it. */}
          <div className="flex items-baseline gap-3 max-sm:basis-full">
            <h1
              id="decks-title"
              ref={titleRef}
              tabIndex={-1}
              className="text-2xl font-semibold tracking-tight"
            >
              Decks
            </h1>
            {state.status === 'ready' ? (
              <p className="text-sm text-muted-foreground">
                {searching ? `${found.length} of ` : ''}
                {decks.length} {decks.length === 1 ? 'deck' : 'decks'}
              </p>
            ) : null}
          </div>
          {state.status === 'unavailable' ? null : (
            <div className="flex flex-wrap items-center gap-2">
              {/* Without a deck there is nothing to review or group. A phone keeps its first screen for the decks: both
                  are one press away there too, in the navigation and in each deck's menu. */}
              {none ? null : (
                <Link
                  to="/review"
                  search={{ mine: true }}
                  className={cn(buttonVariants({ variant: 'ghost' }), 'max-sm:hidden')}
                >
                  <ListChecksIcon aria-hidden="true" />
                  Review cards
                </Link>
              )}
              {groups.ready && !none ? (
                <Button
                  type="button"
                  variant="outline"
                  className="max-sm:hidden"
                  aria-haspopup="dialog"
                  onClick={() => open({ kind: 'group' })}
                >
                  <FolderPlusIcon aria-hidden="true" />
                  New group
                </Button>
              ) : null}
              {newAction}
              {importAction}
            </div>
          )}
        </div>
        <p role="status" className="sr-only">
          {searching ? `${found.length} of ${decks.length} decks` : announcement}
        </p>
        {groups.problem === null ? null : (
          <Alert variant="destructive">
            <CircleAlertIcon aria-hidden="true" />
            <AlertTitle>The groups were not saved</AlertTitle>
            <AlertDescription>{groups.problem}</AlertDescription>
          </Alert>
        )}
        {groups.ready && groups.groups.length === 0 && decks.length > 1 ? (
          <div
            data-slot="group-presets"
            className="flex flex-wrap items-center gap-x-3 gap-y-2 text-sm text-muted-foreground"
          >
            <span>Sort your decks into groups and fold away the ones you are not playing.</span>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => {
                groups.create(PRESET_GROUPS)
                setAnnouncement(`Added the groups ${PRESET_GROUPS.join(', ')}.`)
              }}
            >
              Add {PRESET_GROUPS.slice(0, -1).join(', ')} and {PRESET_GROUPS.at(-1)}
            </Button>
          </div>
        ) : null}

        {state.status === 'loading' ? (
          <Loading label="Loading your decks…">
            <RowsSkeleton />
          </Loading>
        ) : null}

        {state.status === 'failed' ? (
          <Alert variant="destructive">
            <CircleAlertIcon aria-hidden="true" />
            <AlertTitle>Could not load your decks</AlertTitle>
            <AlertDescription>{state.message}</AlertDescription>
            <div className="mt-2">
              {state.sessionEnded ? (
                <Link to="/login" search={{ next: '/decks' }} className={buttonVariants()}>
                  Sign in
                </Link>
              ) : (
                <Button type="button" onClick={reload}>
                  Retry
                </Button>
              )}
            </div>
          </Alert>
        ) : null}

        {state.status === 'unavailable' ? (
          <Alert variant="warning" role="status">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>This server keeps no decks</AlertTitle>
            <AlertDescription>
              It runs without a database, so decks cannot be saved or listed. You can still play with its
              built-in decks.
            </AlertDescription>
            <div className="mt-2">
              <Link to="/new" className={buttonVariants({ variant: 'outline' })}>
                Create game
              </Link>
            </div>
          </Alert>
        ) : null}

        {state.status === 'ready' && decks.length === 0 ? (
          <EmptyState
            icon={LibraryIcon}
            title="You have no decks yet"
            action={
              <>
                {importAction}
                {newAction}
              </>
            }
          >
            Import a list from Arena, MTG Online, Moxfield or Archidekt, or start an empty deck. Each deck
            shows whether the game can play every card in it.
          </EmptyState>
        ) : null}

        {findable ? (
          <div data-slot="find-decks" className="flex flex-wrap items-center gap-2">
            <Input
              type="search"
              aria-label="Search your decks"
              placeholder="Find a deck"
              value={typed}
              className="min-w-0 flex-1 basis-40 sm:max-w-sm"
              onChange={(event) => setTyped(event.target.value)}
            />
            <NativeSelect
              aria-label="Sort by"
              value={order}
              onChange={(event) =>
                setOrder(DECK_ORDERS.find((entry) => entry.key === event.target.value)?.key ?? 'saved')
              }
            >
              {DECK_ORDERS.map(({ key, label }) => (
                <NativeSelectOption key={key} value={key}>
                  {label}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </div>
        ) : null}

        {decks.length > 0 ? (
          // The gutter is kept, so the rows do not change width when a deleted deck ends the scrolling.
          <div className="min-h-0 flex-1 sm:overflow-y-auto sm:[scrollbar-gutter:stable]">
            {searching && found.length === 0 ? (
              <EmptyState
                title="No decks match"
                action={
                  <Button type="button" variant="outline" onClick={() => setTyped('')}>
                    Clear search
                  </Button>
                }
              >
                Search looks at a deck’s name, its commanders and its format.
              </EmptyState>
            ) : groups.ready && groups.groups.length > 0 && !searching ? (
              <GroupedDecks
                decks={found}
                groups={groups}
                onRename={(group) => open({ kind: 'group', group })}
                onAnnounce={setAnnouncement}
                renderRow={(deck, section) => (
                  <DeckRow
                    key={deck.id}
                    deck={deck}
                    api={api}
                    now={now}
                    onDelete={askDelete}
                    onPlay={askPlay}
                    onChoose={askOpponents}
                    atOnce={quick.atOnce}
                    starting={quick.starting === deck.id}
                    groups={groupList}
                    memberOf={memberships.get(deck.id)}
                    section={section}
                    onToggleGroup={toggleGroup}
                    onNewGroup={askNewGroup}
                  />
                )}
              />
            ) : (
              <ul
                aria-label="Your decks"
                {...anchor('decks.list')}
                aria-busy={state.status === 'ready' && state.refreshing}
                className="grid gap-2"
              >
                {found.map((deck) => (
                  <DeckRow
                    key={deck.id}
                    deck={deck}
                    api={api}
                    now={now}
                    onDelete={askDelete}
                    onPlay={askPlay}
                    onChoose={askOpponents}
                    atOnce={quick.atOnce}
                    starting={quick.starting === deck.id}
                    groups={groups.ready ? groupList : undefined}
                    onToggleGroup={toggleGroup}
                    onNewGroup={askNewGroup}
                  />
                ))}
              </ul>
            )}
          </div>
        ) : null}
      </section>

      {quick.dialog}
      {overlay?.kind === 'group' ? (
        <GroupNameDialog
          key={overlay.key}
          initial={overlay.group?.name}
          deckName={overlay.deck?.name}
          onSubmit={(name) => {
            if (overlay.deck !== undefined) {
              groups.createWithDeck(name, overlay.deck.id)
              setAnnouncement(`Added the group “${name}” with “${overlay.deck.name}” in it.`)
            } else if (overlay.group === undefined) {
              groups.create([name])
              setAnnouncement(`Added the group “${name}”.`)
            } else {
              groups.rename(overlay.group.id, name)
              setAnnouncement(`Renamed the group to “${name}”.`)
            }
          }}
          onClosed={() => closed(overlay.key)}
        />
      ) : null}

      {overlay?.kind === 'new' ? (
        <NewDeckDialog key={overlay.key} api={api} onSaved={saved} onClosed={() => closed(overlay.key)} />
      ) : null}
      {overlay?.kind === 'import' ? (
        <ImportDialog key={overlay.key} api={api} onSaved={saved} onClosed={() => closed(overlay.key)} />
      ) : null}
      {overlay?.kind === 'delete' ? (
        <DeleteDeckDialog
          key={overlay.key}
          api={api}
          deck={overlay.deck}
          onDeleted={deleted}
          onClosed={() => closed(overlay.key)}
        />
      ) : null}
    </PageShell>
  )
}
