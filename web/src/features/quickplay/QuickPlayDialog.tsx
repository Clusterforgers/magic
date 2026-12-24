import { Link, useNavigate } from '@tanstack/react-router'
import { BotIcon, CircleAlertIcon, UsersIcon } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button, buttonVariants } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { useAuth, useAuthStore } from '@/features/auth/context'
import { loadGuestName, saveGuestName } from '@/features/browser/guestName'
import { describeApiError } from '@/features/create/apiErrors'
import { BOT_LEVELS } from '@/features/create/botLevels'
import { nameProblem, pickBotPrecons } from '@/features/create/form'
import { saveInvites } from '@/lib/invites'
import { fragmentOf, seatLinkPath } from '@/lib/seatLink'
import { startOnArrival } from '@/lib/startOnArrival'
import { ApiError, api as sharedApi } from '@/net/api'
import type { Api, BotLevel } from '@/net/api'
import { cachedDecks, cachedPrecons } from '@/net/listCache'
import { decksApi } from '@/net/decks'
import type { DecksApi } from '@/net/decks'
import { preconsApi } from '@/net/precons'
import type { PreconsApi } from '@/net/precons'
import {
  ANY_PRECON,
  botsIn,
  gameFormatOf,
  isPrecon,
  loadChoice,
  loadLastDeck,
  quickRequest,
  saveChoice,
  saveLastDeck,
  TABLE_SIZES,
} from './quickPlay'
import type { Against, PlayDeck, QuickChoice } from './quickPlay'

/** The calls a quick game is made with. */
export interface QuickPlayApis {
  games: Pick<Api, 'createGame' | 'listDecks'>
  precons: Pick<PreconsApi, 'list'>
  decks: Pick<DecksApi, 'list'>
}

const SHARED: QuickPlayApis = { games: sharedApi, precons: preconsApi, decks: decksApi }

/** What `QuickPlayDialog` takes. */
export interface QuickPlayDialogProps {
  /** The deck to play; null offers a random precon and the account's own decks. */
  deck: PlayDeck | null
  /** False while the dialog closes; it stays mounted until `onClosed`. */
  open: boolean
  onCancel(): void
  onClosed(): void
  /** The element that takes focus when the dialog closes; null leaves that to the dialog. */
  returnFocus?(): HTMLElement | null
  /** Any of the shared clients replaced: a fixture's or a test's. */
  apis?: Partial<QuickPlayApis>
}

const AGAINST: readonly { value: Against; label: string; words: string; icon: typeof BotIcon }[] = [
  { value: 'bots', label: 'Bots', words: 'The game starts at once.', icon: BotIcon },
  { value: 'friends', label: 'Friends', words: 'Opens a lobby with a link to share.', icon: UsersIcon },
]

const CHOICE =
  'relative flex cursor-pointer items-center justify-center gap-2 rounded-lg border border-border-strong px-3 py-2 has-checked:border-primary has-checked:bg-muted has-focus-visible:ring-3 has-focus-visible:ring-ring pointer-coarse:min-h-11'

/** Why a deck could not be played: its own trouble named, anything else in the create form's words. */
function failureText(error: unknown, deck: PlayDeck): string {
  if (error instanceof ApiError && error.status === 422) return `${deck.name} has no cards a game can play.`
  if (error instanceof ApiError && error.code === 'unknown_deck')
    return `${deck.name} is no longer on the server. Reload the page to see the decks it has now.`
  return describeApiError(error)
}

/**
 * "Play <deck>": who sits opposite and how many play, then one button. Against bots the game starts at once; with
 * friends its lobby opens with the deck already chosen. The choices are remembered, so the next game is one press. A
 * guest also gives a name.
 */
export function QuickPlayDialog({
  deck,
  open,
  onCancel,
  onClosed,
  returnFocus = () => null,
  apis,
}: QuickPlayDialogProps) {
  const { games, precons, decks } = { ...SHARED, ...apis }
  const navigate = useNavigate()
  const auth = useAuthStore()
  const account = useAuth((state) => (state.status === 'signed-in' ? (state.user?.username ?? null) : null))
  const [choice, setChoice] = useState<QuickChoice>(loadChoice)
  const [mine, setMine] = useState<PlayDeck[]>([])
  // The last deck comes first; one the account owns only once its list says the deck is still there.
  const [last] = useState(() => (deck === null ? loadLastDeck() : null))
  const [picked, setPicked] = useState<PlayDeck>(
    deck ?? (last !== null && isPrecon(last) ? last : ANY_PRECON),
  )
  const chosen = useRef(false)
  const [name, setName] = useState(loadGuestName)
  const [problem, setProblem] = useState<string | null>(null)
  const [failure, setFailure] = useState<string | null>(null)
  const [pending, setPending] = useState(false)
  const nameField = useRef<HTMLInputElement>(null)
  const start = useRef<HTMLButtonElement>(null)
  const bots = choice.against === 'bots'

  // The account's decks are an offer beside the random precon: a list that fails leaves just that.
  const lists = deck === null && account !== null
  const precon = last !== null && isPrecon(last) ? last : null
  const asksDeck = lists || (deck === null && precon !== null)
  useEffect(() => {
    if (!lists) return
    let stale = false
    cachedDecks(decks).then(
      (list) => {
        if (stale) return
        const own = list.map(({ id, name: title, format }) => ({ id, name: title, format }))
        setMine(own)
        const again = own.find((entry) => entry.id === last?.id)
        if (again !== undefined && !chosen.current) setPicked(again)
      },
      () => undefined,
    )
    return () => {
      stale = true
    }
  }, [lists, decks, last])

  const offered = [ANY_PRECON, ...(precon === null ? [] : [precon]), ...mine]

  async function make(seatName: string): Promise<void> {
    const count = botsIn(choice)
    const commander = gameFormatOf(picked) === 'commander'
    const botDecks =
      commander && count > 0 ? pickBotPrecons((await cachedPrecons(precons)).precons, count) : []
    if (commander && count > 0 && botDecks.length === 0) {
      setFailure('This server has no Commander precon for the bots. Play with friends instead.')
      return
    }
    const builtIn = commander ? [] : await games.listDecks()
    const created = await games.createGame(quickRequest(choice, seatName, picked, builtIn, botDecks))
    const seat = created.seats.find((made) => made.seat === 0)
    if (seat === undefined) {
      setFailure('The server made the game but gave no seat for you. Try again.')
      return
    }
    saveInvites({
      game: created.game,
      ...(bots || created.code === undefined ? {} : { code: created.code }),
      seats: [{ seat: 0, name: seatName, token: seat.token }],
    })
    if (bots) startOnArrival(created.game)
    if (account !== null) void auth.getState().loadGames()
    // The dialog stays busy until the game page stands, so a second press makes no second game.
    await navigate({
      to: '/game/$gameId',
      params: { gameId: created.game },
      hash: fragmentOf(seatLinkPath(created.game, 0, seat.token)),
    })
  }

  function submit(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault()
    if (pending) return
    const wrong = account === null ? nameProblem(name) : null
    setProblem(wrong)
    if (wrong !== null) {
      nameField.current?.focus()
      return
    }
    if (account === null) saveGuestName(name.trim())
    saveChoice(choice)
    saveLastDeck(picked)
    setFailure(null)
    setPending(true)
    make(account ?? name.trim())
      .catch((error: unknown) => setFailure(failureText(error, picked)))
      .finally(() => setPending(false))
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        // A request in flight may already hold the seat, and its token is only ever shown to this page.
        if (!next && !pending) onCancel()
      }}
      onOpenChangeComplete={(isOpen) => {
        if (!isOpen) onClosed()
      }}
    >
      <DialogContent
        className="max-w-md"
        // A remembered choice needs one press of Enter; a guest without a name types it first.
        initialFocus={() => (account === null && name === '' ? nameField.current : start.current)}
        finalFocus={() => returnFocus() ?? true}
        data-slot="quick-play"
      >
        <form noValidate aria-busy={pending} className="grid gap-4" onSubmit={submit}>
          <div className="grid gap-1">
            <DialogTitle className="[overflow-wrap:anywhere]">
              {deck === null ? 'Quick game' : `Play ${deck.name}`}
            </DialogTitle>
            <DialogDescription>
              {gameFormatOf(picked) === 'commander' ? 'A Commander game.' : 'A Normal game.'}
            </DialogDescription>
          </div>
          {account === null ? (
            <div className="grid gap-2">
              <Label htmlFor="quick-name">Your name</Label>
              <Input
                ref={nameField}
                id="quick-name"
                name="name"
                value={name}
                readOnly={pending}
                autoComplete="nickname"
                aria-invalid={problem === null ? undefined : true}
                aria-describedby={problem === null ? undefined : 'quick-name-problem'}
                onChange={(event) => {
                  setName(event.target.value)
                  setProblem(null)
                }}
              />
              {problem === null ? null : (
                <p id="quick-name-problem" className="text-sm text-destructive">
                  {problem}
                </p>
              )}
            </div>
          ) : null}
          {asksDeck ? (
            <div className="grid gap-2">
              <Label htmlFor="quick-deck">Your deck</Label>
              <NativeSelect
                id="quick-deck"
                value={picked.id}
                className="w-full"
                onChange={(event) => {
                  chosen.current = true
                  setPicked(offered.find((entry) => entry.id === event.target.value) ?? ANY_PRECON)
                }}
              >
                {offered.map((entry) => (
                  <NativeSelectOption key={entry.id} value={entry.id}>
                    {entry.name}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </div>
          ) : null}
          <fieldset className="grid gap-2" disabled={pending}>
            <legend className="mb-1 text-sm font-medium">Play against</legend>
            <div className="grid grid-cols-2 gap-2">
              {AGAINST.map(({ value, label, words, icon: Icon }) => (
                <label key={value} className={`${CHOICE} flex-col gap-1 text-center`}>
                  <input
                    type="radio"
                    name="against"
                    value={value}
                    checked={choice.against === value}
                    className="absolute inset-0 cursor-pointer opacity-0"
                    onChange={() => setChoice({ ...choice, against: value })}
                  />
                  <span className="flex items-center gap-2 text-base font-medium">
                    <Icon aria-hidden="true" className="size-5" />
                    {label}
                  </span>
                  <span className="text-sm text-muted-foreground">{words}</span>
                </label>
              ))}
            </div>
          </fieldset>
          <div className="grid grid-cols-2 items-end gap-2">
            <fieldset className="grid gap-2" disabled={pending}>
              <legend className="mb-1 text-sm font-medium">Players, you included</legend>
              <div className="grid grid-cols-3 gap-2">
                {TABLE_SIZES.map((size) => (
                  <label key={size} className={`${CHOICE} text-base font-medium tabular-nums`}>
                    <input
                      type="radio"
                      name="players"
                      value={size}
                      checked={choice.players === size}
                      className="absolute inset-0 cursor-pointer opacity-0"
                      onChange={() => setChoice({ ...choice, players: size })}
                    />
                    {size}
                  </label>
                ))}
              </div>
            </fieldset>
            {/* Kept in place with friends, so the dialog does not change its height under the pointer. */}
            <div className={bots ? 'grid gap-2' : 'invisible grid gap-2'}>
              <Label htmlFor="quick-level">Bots play</Label>
              <NativeSelect
                id="quick-level"
                value={choice.level}
                disabled={!bots}
                className="w-full"
                onChange={(event) => setChoice({ ...choice, level: event.target.value as BotLevel })}
              >
                {BOT_LEVELS.map((level) => (
                  <NativeSelectOption key={level.level} value={level.level}>
                    {level.short}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </div>
          </div>
          {failure === null ? null : (
            <Alert variant="destructive">
              <CircleAlertIcon aria-hidden="true" />
              <AlertDescription className="text-foreground">{failure}</AlertDescription>
            </Alert>
          )}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <Link to="/new" className={buttonVariants({ variant: 'ghost' })}>
              More options
            </Link>
            <Button ref={start} type="submit" size="lg" loading={pending}>
              {bots ? 'Start game' : 'Open lobby'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
