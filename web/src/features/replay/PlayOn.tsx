/** "Play on from here": the button of a replay and the window that opens a game from the step on the table. */
import { useNavigate } from '@tanstack/react-router'
import { BotIcon, SwordsIcon, UserPlusIcon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { BOT_LEVELS } from '@/features/create/botLevels'
import { useAuthStore } from '@/features/auth/context'
import { readyOnArrival } from '@/lib/startOnArrival'
import type { Fetch } from '@/net/api'
import { loadPlayOnOffer, playOn } from '@/net/playOn'
import type { PlayerId, PlayOnOffer, PlayOnSeat } from '@/protocol/generated'

type Load = PlayOnOffer | 'loading' | { problem: string }

/** What the server offers for `game`, asked once `wanted`; `again` asks anew after a failure. */
export function usePlayOnOffer(
  game: string,
  wanted: boolean,
  fetch?: Fetch,
): { load: Load; again: () => void } {
  const [load, setLoad] = useState<Load>('loading')
  const [tries, setTries] = useState(0)
  useEffect(() => {
    if (!wanted) return undefined
    const abort = new AbortController()
    loadPlayOnOffer(game, fetch, abort.signal).then(
      (offer) => {
        if (!abort.signal.aborted) setLoad(offer)
      },
      (error: unknown) => {
        if (!abort.signal.aborted)
          setLoad({ problem: error instanceof Error ? error.message : String(error) })
      },
    )
    return () => abort.abort()
  }, [game, wanted, fetch, tries])
  return {
    load,
    again: () => {
      setLoad('loading')
      setTries((count) => count + 1)
    },
  }
}

const isOffer = (load: Load): load is PlayOnOffer => typeof load === 'object' && 'until' in load

/** The button; it opens the window at any step, which says why where the game cannot go on. */
export function PlayOnButton({
  onOpen,
  short = false,
  sign = false,
}: {
  onOpen: () => void
  short?: boolean
  /** Its sign alone, where a phone shows the way back to the table beside it. */
  sign?: boolean
}) {
  return (
    <Button
      size="sm"
      variant="outline"
      data-slot="replay-play-on"
      title="Play this turn again, against bots or friends"
      className="shrink-0"
      onClick={onOpen}
    >
      <SwordsIcon aria-hidden="true" />
      <span className={sign ? 'sr-only' : undefined}>{short ? 'Play on' : 'Play on from here'}</span>
    </Button>
  )
}

/** Who plays one seat: a bot, or a friend who comes by the link. */
function SeatRow({
  seat,
  step,
  friend,
  onFriend,
}: {
  seat: PlayOnSeat
  step: number
  friend: boolean
  onFriend: (on: boolean) => void
}) {
  const fixed = seat.bot || step >= seat.until
  return (
    <li className="flex min-h-11 items-center gap-3 px-3 py-1.5">
      <span className="min-w-0 flex-1 truncate font-medium">{seat.name}</span>
      {fixed ? (
        <span className="text-sm text-muted-foreground">{seat.bot ? 'Bot' : 'Out of the game'}</span>
      ) : (
        <div role="group" aria-label={`Who plays ${seat.name}`} className="flex gap-1">
          <Button
            size="sm"
            variant={friend ? 'ghost' : 'outline'}
            className={friend ? 'text-muted-foreground' : 'border-primary'}
            aria-pressed={!friend}
            onClick={() => onFriend(false)}
          >
            <BotIcon aria-hidden="true" />
            Bot
          </Button>
          <Button
            size="sm"
            variant={friend ? 'outline' : 'ghost'}
            className={friend ? 'border-primary' : 'text-muted-foreground'}
            aria-pressed={friend}
            onClick={() => onFriend(true)}
          >
            <UserPlusIcon aria-hidden="true" />
            Friend
          </Button>
        </div>
      )}
    </li>
  )
}

interface PlayOnDialogProps {
  game: string
  /** The step on the table, counted from 0, and the turn it lies in. */
  step: number
  turn: number
  open: boolean
  onOpenChange: (open: boolean) => void
  load: Load
  again: () => void
  /** Goes to another step of the replay. */
  onStep: (step: number) => void
  fetch?: Fetch
}

export function PlayOnDialog({
  game,
  step,
  turn,
  open,
  onOpenChange,
  load,
  again,
  onStep,
  fetch,
}: PlayOnDialogProps) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md" data-slot="play-on-window">
        <DialogTitle>{turn === 0 ? 'Play on from the start' : `Play on from turn ${turn}`}</DialogTitle>
        {load === 'loading' ? (
          <p role="status" className="text-muted-foreground">
            Checking this game against today’s rules…
          </p>
        ) : !isOffer(load) ? (
          <>
            <p role="alert">{load.problem}</p>
            <Button onClick={again}>Try again</Button>
          </>
        ) : step >= load.until ? (
          <>
            <p>{load.why}</p>
            {load.until === 0 ? null : (
              <Button autoFocus onClick={() => onStep(load.until - 1)}>
                Go to the last step you can play from
              </Button>
            )}
          </>
        ) : (
          <Seats game={game} step={step} offer={load} fetch={fetch} />
        )}
      </DialogContent>
    </Dialog>
  )
}

function Seats({
  game,
  step,
  offer,
  fetch,
}: {
  game: string
  step: number
  offer: PlayOnOffer
  fetch: Fetch | undefined
}) {
  const navigate = useNavigate()
  const auth = useAuthStore()
  const [friends, setFriends] = useState<ReadonlySet<PlayerId>>(new Set())
  const [level, setLevel] = useState(offer.level)
  const [going, setGoing] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const others = offer.seats.filter((seat) => seat.seat !== offer.seat)
  const invited = others.filter((seat) => friends.has(seat.seat) && !seat.bot && step < seat.until)
  const bots = others.length > invited.length
  const start = (): void => {
    setGoing(true)
    setProblem(null)
    playOn(game, { step, friends: invited.map((seat) => seat.seat), level }, fetch)
      .then(async (table) => {
        // With bots alone there is nobody to wait for; with friends the lobby has the link to send.
        if (invited.length === 0) readyOnArrival(table.game)
        if (auth.getState().status === 'signed-in') void auth.getState().loadGames()
        await navigate({ to: '/game/$gameId', params: { gameId: table.game } })
      })
      .catch((error: unknown) => {
        setProblem(error instanceof Error ? error.message : String(error))
        setGoing(false)
      })
  }
  return (
    <>
      <DialogDescription>
        A new game starts from this moment, with you in your own seat. The old one stays as it was. The
        libraries are shuffled again, and the new game does not count in your stats.
      </DialogDescription>
      <ul aria-label="Who plays" className="divide-y rounded-lg border">
        {others.map((seat) => (
          <SeatRow
            key={seat.seat}
            seat={seat}
            step={step}
            friend={friends.has(seat.seat)}
            onFriend={(on) =>
              setFriends((before) => {
                const after = new Set(before)
                if (on) after.add(seat.seat)
                else after.delete(seat.seat)
                return after
              })
            }
          />
        ))}
      </ul>
      {/* A row each on a phone, where the longer word would wrap and the window grow as a friend is chosen. */}
      <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
        <label className="flex min-w-0 items-center gap-2 text-sm">
          Bots play
          <NativeSelect
            size="sm"
            disabled={!bots}
            value={level}
            onChange={(event) => {
              const chosen = BOT_LEVELS.find((one) => one.level === event.target.value)
              if (chosen !== undefined) setLevel(chosen.level)
            }}
          >
            {BOT_LEVELS.map((one) => (
              <NativeSelectOption key={one.level} value={one.level}>
                {one.short}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </label>
        <Button autoFocus size="lg" loading={going} data-slot="play-on-start" onClick={start}>
          {invited.length === 0 ? 'Play' : invited.length === 1 ? 'Invite a friend' : 'Invite friends'}
        </Button>
      </div>
      {problem === null ? null : (
        <p role="alert" className="text-sm text-destructive">
          {problem}
        </p>
      )}
    </>
  )
}
