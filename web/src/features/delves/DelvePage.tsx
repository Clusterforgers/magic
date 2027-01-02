/**
 * `/delves/$delveId`: one run, in the dungeon's look. The run header (Heat, hearts, seed, the party's life and relics),
 * then the stage of the run: the lobby with the deck picker, the boss fight (its portrait, card, phases and a link to
 * the table), the camp scenes, or the end; then the descent with the votes on the next camp. The page reads the run
 * every few seconds, which also reads a finished fight back.
 */
import { Link } from '@tanstack/react-router'
import { CircleAlertIcon, DoorOpenIcon, ShieldIcon, TrophyIcon } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { CopyButton } from '@/components/CopyButton'
import { Loading } from '@/components/Loading'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button, buttonVariants } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Skeleton } from '@/components/ui/skeleton'
import { usePageTitle } from '@/hooks/usePageTitle'
import { delvesApi } from '@/net/delves'
import type { DelvesApi } from '@/net/delves'
import { cn } from '@/lib/utils'
import type { DelveAction, DelveContent, DelveView } from '@/protocol/generated'
import { BossLadder } from './BossLadder'
import { BallotPanel } from './BallotPanel'
import { DelveOffer } from './DelveOffer'
import { asks, PARTY_VOTES_FROM, votesOn } from './partyVote'
import { loadPickerDecks, notePlayed, readPlayed } from './deckPicker'
import type { LastPlayed, PickerDecks } from './deckPicker'
import { BossIntro } from './BossIntro'
import { DescendPanel } from './DescendPanel'
import { PICKER_DIALOG, DeckPicker } from './DeckPicker'
import { FightLog } from './FightLog'
import { floorTheme, heatTier, lastFight, listOf, nextStep, regroupLife } from './model'
import type { FindCard } from './findCard'
import { DescentNotice } from './DescentNotice'
import { PartyLobby } from './PartyLobby'
import { ResultPanel } from './ResultPanel'
import { RunHeader } from './RunHeader'
import { errorText } from './words'
import { RevivalNote } from './DelvesRules'
import { VotePanel } from './VotePanel'

/** What the party reads at the next fight after it lost the last one; the server words the chronicle's last line. */
const LOSS_NOTE = {
  lost: 'The party was beaten back and lost a heart',
  retreated: 'The party retreated and lost a heart',
  closed: 'The fight’s table closed without a result, which counts as a lost fight: the party lost a heart',
} as const

/** The host's way out of a fight: it counts as lost, with the heart it costs and the life the heroes regroup at. */
function RetreatButton({
  hearts,
  regroup,
  busy,
  onRetreat,
}: {
  hearts: number
  /** The life every hero regroups at: full before the first boss, half later. */
  regroup: 'full' | 'half'
  busy: boolean
  onRetreat: () => void
}) {
  const [asking, setAsking] = useState(false)
  return (
    <>
      <Button
        variant="outline"
        className="justify-self-start"
        disabled={busy}
        onClick={() => setAsking(true)}
      >
        Retreat
      </Button>
      <AlertDialog open={asking} onOpenChange={setAsking}>
        <AlertDialogContent>
          <AlertDialogTitle>Retreat from the fight?</AlertDialogTitle>
          <AlertDialogDescription>
            {hearts > 1
              ? `The fight counts as lost: the party loses a heart (${hearts - 1} left), every hero regroups at ${regroup} life and the boss is faced again from the start.`
              : 'This is the last heart: retreating ends the run in defeat.'}
          </AlertDialogDescription>
          <AlertDialogFooter>
            <Button variant="outline" onClick={() => setAsking(false)}>
              Keep fighting
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                setAsking(false)
                onRetreat()
              }}
            >
              Retreat
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}

function FightPanel({
  view,
  content,
  busy,
  onChooseDeck,
  onRetreat,
}: {
  view: DelveView
  content: DelveContent
  busy: boolean
  /** Opens the deck picker for the caller's hero, whose deck no longer plays. */
  onChooseDeck: () => void
  /** Sends the host's retreat. */
  onRetreat: () => void
}) {
  const status = view.run.status
  const lost = lastFight(view.run)
  const game = typeof status === 'object' && 'Fight' in status ? status.Fight.game : null
  const mine = view.deck_problems.find((problem) => problem.hero === view.me)
  const waiting = view.deck_problems
    .filter((problem) => problem.hero !== view.me)
    .map((problem) => view.run.heroes[problem.hero]?.name ?? `Hero ${problem.hero + 1}`)
  const retreat = view.host ? (
    <RetreatButton
      hearts={view.run.hearts}
      regroup={regroupLife(view.run)}
      busy={busy}
      onRetreat={onRetreat}
    />
  ) : null
  return (
    <BossIntro view={view} content={content}>
      <div className="grid gap-2">
        {lost === 'lost' || lost === 'retreated' || lost === 'closed' ? (
          <p role="status" className="rounded-lg border border-destructive/50 bg-surface p-3 text-sm">
            {LOSS_NOTE[lost]} ({view.run.hearts} left). Every hero regroups at {regroupLife(view.run)} life
            for another try.
          </p>
        ) : null}
        {game !== null ? (
          // The way in and the way out share one row, the way in first.
          <div data-slot="fight-actions" className="flex flex-wrap items-center gap-2">
            <Link
              to="/game/$gameId"
              params={{ gameId: game }}
              className={cn(buttonVariants({ size: 'lg' }), 'w-full sm:w-auto')}
            >
              Enter the fight
            </Link>
            {retreat}
          </div>
        ) : mine !== undefined ? (
          <div className="grid gap-2 rounded-lg border border-destructive/50 bg-surface p-3 text-sm">
            <p>Your deck can no longer be played ({mine.reason}). Choose another to fight this boss.</p>
            <Button className="justify-self-start" onClick={onChooseDeck}>
              Choose another deck
            </Button>
          </div>
        ) : waiting.length > 0 ? (
          <p role="status" className="text-sm text-muted-foreground">
            Waiting for {waiting.join(', ')} to choose another deck.
          </p>
        ) : (
          <p role="status" className="text-sm text-muted-foreground">
            The fight is being prepared…
          </p>
        )}
        {game !== null ? null : retreat}
      </div>
      <RevivalNote />
    </BossIntro>
  )
}

function EndPanel({ view, content }: { view: DelveView; content: DelveContent }) {
  const status = view.run.status
  const won = status === 'Victory'
  const Icon = won ? TrophyIcon : ShieldIcon
  const bosses = view.run.map.nodes.filter((node) => node.kind === 'boss')
  const cleared = bosses.filter((node) => view.run.cleared.includes(node.id)).length
  return (
    <section
      aria-label="The end"
      className={cn(
        'grid justify-items-center gap-3 rounded-xl border-2 bg-delve-stone p-6 text-center shadow-e2',
        won ? 'border-relic' : 'border-border-strong',
      )}
    >
      <Icon aria-hidden="true" className={cn('size-12', won ? 'text-relic' : 'text-muted-foreground')} />
      <h2 className="text-2xl font-semibold">
        {won ? 'Victory!' : status === 'Defeat' ? 'The party fell' : 'The party turned back'}
      </h2>
      <dl aria-label="Run summary" className="grid grid-cols-2 gap-x-6 gap-y-1 text-sm sm:grid-cols-4">
        <dt className="text-muted-foreground">Bosses</dt>
        <dd className="font-semibold">
          {cleared} of {bosses.length}
        </dd>
        <dt className="text-muted-foreground">Hearts left</dt>
        <dd className="font-semibold">{view.run.hearts}</dd>
        <dt className="text-muted-foreground">Heat</dt>
        <dd className="font-semibold">
          {view.run.heat} · {heatTier(view.run.heat).name}
        </dd>
        <dt className="text-muted-foreground">Rooms</dt>
        <dd className="font-semibold">{view.run.cleared.length}</dd>
        <dt className="text-muted-foreground">Floors cleared</dt>
        <dd className="font-semibold">{view.run.floors_cleared}</dd>
      </dl>
      <ul aria-label="Heroes" className="grid w-full max-w-prose gap-1 text-left text-sm">
        {view.run.heroes.map((hero, at) => (
          // The name and the figures share one row at every width; the relics' names follow on a line of their own.
          <li
            key={`${at}-${hero.name}`}
            data-slot="summary-hero"
            className="grid grid-cols-[minmax(0,1fr)_auto] items-baseline gap-x-2 border-b py-1"
          >
            <span className="truncate font-medium">{hero.name}</span>
            <span
              data-slot="summary-figures"
              className="whitespace-nowrap text-muted-foreground tabular-nums"
            >
              {hero.life} life · {hero.gold} gold · {hero.relics.length}{' '}
              {hero.relics.length === 1 ? 'relic' : 'relics'}
            </span>
            {hero.relics.length > 0 ? (
              <span data-slot="summary-relics" className="col-span-full text-xs text-muted-foreground">
                {` (${hero.relics.map((id) => content.cards.find((c) => c.id === id)?.name ?? id).join(', ')})`}
              </span>
            ) : null}
          </li>
        ))}
      </ul>
      <p className="max-w-prose text-sm text-muted-foreground">
        Seed code <strong className="font-mono text-foreground">{view.seed}</strong> replays this ladder for
        another party.
      </p>
      <div className="flex flex-wrap justify-center gap-2">
        <CopyButton text={view.seed} label="Copy seed code">
          Copy seed code
        </CopyButton>
        <Link to="/delves" className={buttonVariants({ variant: 'outline' })}>
          Back to Delves
        </Link>
      </div>
    </section>
  )
}

function RoomPanel({
  view,
  content,
  act,
  busy,
  find,
}: {
  view: DelveView
  content: DelveContent
  act: (action: DelveAction) => void
  busy: boolean
  find?: FindCard
}) {
  const me = view.me === undefined ? undefined : view.run.heroes[view.me]
  const offer = me?.offers[0]
  // The party vote stands in for the offer it decides: the asker's relic pick, a party event.
  const ballot = view.run.ballot
  const held =
    asks(ballot, view.me) ||
    (offer !== undefined &&
      typeof offer === 'object' &&
      'Event' in offer &&
      votesOn(ballot, offer.Event.event))
  const waiting = view.run.heroes.filter((h) => h.offers.length > 0).map((h) => h.name)
  const boss = content.bosses.find((entry) => entry.id === view.boss)
  const ways = view.run.map.nodes.find((n) => n.id === view.run.at)?.next.length ?? 0
  return (
    <div className="grid gap-3">
      {lastFight(view.run) === 'won' ? (
        <p
          role="status"
          className="flex items-center gap-2 rounded-xl border-2 border-relic bg-delve-stone p-3 text-sm font-medium"
        >
          <TrophyIcon aria-hidden="true" className="size-5 text-relic" />
          {boss ? `${boss.name} falls!` : 'The boss falls!'}{' '}
          {view.run.descending
            ? `Each hero takes 50 gold and picks loot, then the party descends to floor ${view.run.floor + 1}.`
            : 'Each hero heals 15, takes 50 gold and picks loot.'}
        </p>
      ) : null}
      <BallotPanel view={view} content={content} act={act} busy={busy} />
      {offer && me && !held ? (
        <DelveOffer
          offer={offer}
          gold={me.gold}
          life={me.life}
          content={content}
          busy={busy}
          find={find}
          mirror={view.mirror ?? []}
          hero={me}
          partyVotes={view.run.content >= PARTY_VOTES_FROM && view.run.heroes.length > 1}
          onPick={(pick) => act({ kind: 'pick', pick })}
        />
      ) : null}
      {waiting.length > 0 && !offer && ballot === undefined ? (
        <p role="status" className="rounded-xl border bg-surface p-4 text-sm text-muted-foreground">
          Waiting for {listOf(waiting)} to pick.{' '}
          {view.run.descending
            ? `Then the party descends to floor ${view.run.floor + 1}.`
            : ways > 1
              ? 'Then the party votes for the next camp.'
              : 'Then the party moves on.'}
        </p>
      ) : null}
    </div>
  )
}

/** Reads the content, follows the run over its socket (a read in its place while the socket is down) and sends actions. */
function useDelve(client: DelvesApi, id: string) {
  const [view, setView] = useState<DelveView | null>(null)
  const [content, setContent] = useState<DelveContent | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  // Counts the actions sent: a read that left before an action's answer would show the run without that vote.
  const sent = useRef(0)
  // Actions not answered yet: a frame meanwhile may predate the action, whose answer and own frame follow.
  const pending = useRef(0)
  // The error shown is a failed read's, which the next frame takes back; an action's refusal stays.
  const readFailed = useRef(false)
  useEffect(() => {
    let live = true
    const read = () => {
      const at = sent.current
      return client
        .get(id)
        .then((answer) => live && at === sent.current && setView(answer))
        .catch((caught: unknown) => {
          if (!live) return
          readFailed.current = true
          setError(errorText(caught))
        })
    }
    client
      .content()
      .then((answer) => live && setContent(answer))
      .catch((caught: unknown) => live && setError(errorText(caught)))
    // The socket's first frame is the run brought up to date; without a socket the page reads it once.
    const stop = client.follow?.(id, {
      view: (answer) => {
        if (!live || pending.current > 0) return
        if (readFailed.current) {
          readFailed.current = false
          setError(null)
        }
        setView(answer)
      },
      lost: () => void read(),
    })
    if (stop === undefined) void read()
    return () => {
      live = false
      stop?.()
    }
  }, [client, id])
  const act = useCallback(
    (action: DelveAction) => {
      setBusy(true)
      setError(null)
      sent.current += 1
      pending.current += 1
      readFailed.current = false
      client
        .act(id, action)
        .then(setView)
        .catch((caught: unknown) => setError(errorText(caught)))
        .finally(() => {
          pending.current -= 1
          setBusy(false)
        })
    },
    [client, id],
  )
  return { view, content, error, busy, act }
}

/** The name of where a run stands: the same for every fight, room or map. */
const stageOf = (status: DelveView['run']['status']): string =>
  typeof status === 'string' ? status : (Object.keys(status)[0] ?? '')

/** Shows the top of the page when the run goes on to another stage, which others may have brought about. */
function useTopOfStage(stage: string | null): void {
  const before = useRef(stage)
  useEffect(() => {
    if (before.current !== null && before.current !== stage) window.scrollTo(0, 0)
    before.current = stage
  }, [stage])
}

/** The run page; `/delves/$delveId` renders it with the id of its path. */
export function DelvePage({
  id,
  client = delvesApi,
  loadDecks = loadPickerDecks,
  find,
}: {
  id: string
  client?: DelvesApi
  loadDecks?: () => Promise<PickerDecks>
  /** Finds offered cards' pictures; the card search by default. */
  find?: FindCard
}) {
  usePageTitle('Delve')
  const { view, content, error, busy, act } = useDelve(client, id)
  const [decks, setDecks] = useState<PickerDecks | null>(null)
  const [played, setPlayed] = useState<LastPlayed>(() => readPlayed())
  const [replacing, setReplacing] = useState(false)
  const [ending, setEnding] = useState(false)
  useEffect(() => {
    let live = true
    loadDecks()
      .then((list) => live && setDecks(list))
      .catch(() => live && setDecks({ entries: [], groups: [] }))
    return () => {
      live = false
    }
  }, [loadDecks])
  useTopOfStage(view === null ? null : stageOf(view.run.status))
  if (view === null || content === null) {
    if (error !== null) {
      return (
        <PageShell width="page">
          <Alert variant="destructive">
            <CircleAlertIcon aria-hidden="true" />
            <AlertTitle>Could not load the delve</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        </PageShell>
      )
    }
    return (
      <PageShell width="wide">
        <Loading label="Loading the delve…">
          <Skeleton className="h-32" />
          <Skeleton className="mt-4 h-64" />
        </Loading>
      </PageShell>
    )
  }
  const status = view.run.status
  const fighting = typeof status === 'object' && 'Fight' in status
  const over = status === 'Victory' || status === 'Defeat' || status === 'Abandoned'
  const ladder = <BossLadder view={view} content={content} />
  const step = nextStep(view)
  const me = view.me === undefined ? undefined : view.run.heroes[view.me]
  return (
    <PageShell width="wide" className="grid gap-4 sm:py-6" data-delve-theme={floorTheme(view.run)}>
      <RunHeader view={view} content={content} />
      <DescentNotice view={view} />
      {error !== null ? (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      ) : null}
      <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_18rem]">
        <div className="grid min-w-0 content-start gap-4">
          {status === 'Lobby' ? (
            <>
              <PartyLobby
                view={view}
                act={act}
                busy={busy}
                entries={decks?.entries ?? null}
                groups={decks?.groups ?? []}
                played={played}
                onPlayed={(deck) => setPlayed(notePlayed(deck, new Date()))}
              />
              <section aria-label={view.theme} className="rounded-xl border bg-delve-stone p-4 text-sm">
                {view.story}
              </section>
            </>
          ) : null}
          {step === '' || fighting ? null : (
            <p data-slot="next-step" className="text-sm text-muted-foreground">
              {step}
            </p>
          )}
          {over || status === 'Lobby' ? null : <ResultPanel view={view} />}
          {fighting ? (
            <FightPanel
              view={view}
              content={content}
              busy={busy}
              onChooseDeck={() => setReplacing(true)}
              onRetreat={() => act({ kind: 'retreat' })}
            />
          ) : null}
          <Dialog
            open={fighting && replacing && me !== undefined}
            onOpenChange={(open) => !open && setReplacing(false)}
          >
            <DialogContent className={PICKER_DIALOG}>
              <DialogTitle>Choose a deck for {me?.name}</DialogTitle>
              <DialogDescription>
                Your deck can no longer be played. The new one keeps the cards your rewards added.
              </DialogDescription>
              {me === undefined ? null : (
                <DeckPicker
                  heroName={me.name}
                  entries={decks?.entries ?? null}
                  groups={decks?.groups ?? []}
                  now={Date.now()}
                  current={me.deck?.id ?? null}
                  played={played}
                  onCancel={() => setReplacing(false)}
                  onTake={(deck) => {
                    act({ kind: 'choose_deck', hero: view.me ?? 0, deck })
                    setPlayed(notePlayed(deck, new Date()))
                    setReplacing(false)
                  }}
                />
              )}
            </DialogContent>
          </Dialog>
          {status === 'Map' ? <VotePanel view={view} act={act} busy={busy} /> : null}
          {status === 'FloorCleared' ? <DescendPanel view={view} act={act} busy={busy} /> : null}
          {status === 'Room' ? (
            <RoomPanel view={view} content={content} act={act} busy={busy} find={find} />
          ) : null}
          {over ? <EndPanel view={view} content={content} /> : null}
          {status !== 'Lobby' ? ladder : null}
        </div>
        <aside className="grid content-start gap-4">
          <section aria-labelledby="log-title" className="surface grid gap-2 p-3 text-sm">
            <h2 id="log-title" className="font-semibold">
              Chronicle
            </h2>
            <ol className="grid gap-1 text-muted-foreground">
              {view.run.log.slice(-8).map((line, i) => (
                <li key={`${i}-${line}`} className="border-l-2 border-border pl-2">
                  {line}
                </li>
              ))}
            </ol>
          </section>
          <FightLog run={view.run} content={content} />
          {view.host && !over && status !== 'Lobby' ? (
            <>
              {/* A run action like Retreat: an outline button at the start of the column, not a line of text. */}
              <Button
                variant="outline"
                data-slot="end-run"
                className="justify-self-start"
                disabled={busy}
                onClick={() => setEnding(true)}
              >
                <DoorOpenIcon aria-hidden="true" />
                End the run
              </Button>
              <AlertDialog open={ending} onOpenChange={setEnding}>
                <AlertDialogContent>
                  <AlertDialogTitle>End the run?</AlertDialogTitle>
                  <AlertDialogDescription>
                    The party turns back for good and the run leaves everyone's list. This cannot be undone.
                  </AlertDialogDescription>
                  <AlertDialogFooter>
                    <Button variant="outline" onClick={() => setEnding(false)}>
                      Keep going
                    </Button>
                    <Button
                      variant="destructive"
                      onClick={() => {
                        setEnding(false)
                        act({ kind: 'abandon' })
                      }}
                    >
                      End the run
                    </Button>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            </>
          ) : null}
        </aside>
      </div>
    </PageShell>
  )
}
