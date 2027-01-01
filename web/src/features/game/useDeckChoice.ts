import { notePlayedDeck } from '@/features/again/playedDeck'
import { useCallback, useRef, useState } from 'react'
import type { SeatCredential } from '@/net/api'
import { describeLobbyError, LobbyError } from '@/net/lobbyErrors'
import type { Issue, SeatDeck } from '@/protocol/generated'
import { deckWords, sameDeck, stillWords } from './deckWords'
import type { LobbyApi, Outcome } from './useLobbyControls'

/** A deck the player pressed: the id the server takes and the name to say while it is asked about. */
export interface DeckPick {
  id: string
  name: string
}

/** Why a choice did not go through: the sentence, and for a refused deck what breaks the rules. */
export interface DeckProblem {
  words: string
  issues: readonly Issue[]
  /** The server refused the deck for what it holds (422), not because the request failed. */
  blocked: boolean
}

/** The deck choice as the chooser draws it. */
export interface DeckChoice {
  /** The deck whose request is out. */
  pending: DeckPick | null
  /** The id of the deck the last answer confirmed, while the roster still says the same deck. */
  chosenId: string | null
  /** A sentence about the request now out or the last one that went through, for the polite live region. */
  note: string | null
  /** Why the last request failed, with the deck that is still in force. */
  problem: DeckProblem | null
  choose(pick: DeckPick): void
}

interface Options {
  api: Pick<LobbyApi, 'chooseDeck'>
  game: string
  /** This page's seat. */
  seat: number
  credential: SeatCredential
  /** The deck the roster shows for this seat: null for none, undefined while no roster has said. */
  current: SeatDeck | null | undefined
  run<T>(call: () => Promise<T>): Promise<Outcome<T>>
  /** The server says the game has started; the lobby stops offering changes. */
  stop(words: string): void
}

interface Chosen {
  id: string
  /** What the answer said the table now sees. */
  deck: SeatDeck
  /** What the roster showed when the choice was made. */
  before: SeatDeck | null | undefined
}

const agrees = (a: SeatDeck | null | undefined, b: SeatDeck | null | undefined): boolean =>
  a === b || (a != null && b != null && sameDeck(a, b))

/**
 * Sends the player's choice through `chooseDeck`. The choice shows at once with the request's pending state; a refusal
 * puts the old choice back and says why (a refused deck also lists its issues). An answer names the deck by the three
 * facts the table is told, and its id marks the pressed option for as long as the roster shows that very deck. A deck
 * pressed while another is on its way follows it, the last one pressed alone, so the deck in force is the last press.
 */
export function useDeckChoice({ api, game, seat, credential, current, run, stop }: Options): DeckChoice {
  const [pending, setPending] = useState<DeckPick | null>(null)
  const [chosen, setChosen] = useState<Chosen | null>(null)
  const [result, setResult] = useState<string | null>(null)
  const [problem, setProblem] = useState<DeckProblem | null>(null)

  // The id marks an option only while it still describes the seat's deck: a roster that shows another one has moved on.
  // Until the roster has caught up with the answer it still shows the deck from before it, which does not take the id away.
  const chosenId =
    chosen !== null &&
    (current === undefined || agrees(current, chosen.deck) || agrees(current, chosen.before))
      ? chosen.id
      : null

  const asking = useRef(false)
  const next = useRef<DeckPick | null>(null)

  const choose = useCallback(
    function send(pick: DeckPick): void {
      setProblem(null)
      setResult(null)
      setPending(pick)
      if (asking.current) {
        next.current = pick
        return
      }
      asking.current = true
      void run(() => api.chooseDeck(game, seat, pick.id, credential)).then((outcome) => {
        asking.current = false
        const after = next.current
        next.current = null
        const over =
          outcome.kind === 'failed' && outcome.error instanceof LobbyError && outcome.error.code === 'started'
        if (after !== null && !over) {
          if (after.id !== pick.id || outcome.kind !== 'done') return send(after)
        }
        setPending(null)
        if (outcome.kind === 'busy') return
        if (outcome.kind === 'done') {
          notePlayedDeck(game, pick)
          setChosen({ id: pick.id, deck: outcome.value, before: current })
          setResult(`Your deck is now ${deckWords(outcome.value)}.`)
          return
        }
        const { error } = outcome
        const words = describeLobbyError(error, 'deck')
        if (error instanceof LobbyError && error.code === 'started') {
          stop(words)
          return
        }
        setProblem({
          words: `${stillWords(current)} ${words}`,
          issues: error instanceof LobbyError ? error.issues : [],
          blocked: error instanceof LobbyError && error.code === 'deck_blocked',
        })
      })
    },
    [run, api, game, seat, credential, current, stop],
  )

  return {
    pending,
    chosenId,
    note: pending === null ? result : `Choosing ${pending.name}…`,
    problem,
    choose,
  }
}
