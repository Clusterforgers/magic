import { useCallback, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { useAuth } from '@/features/auth/context'
import { loadGuestName } from '@/features/browser/guestName'
import { quickFailure, SHARED_APIS } from './makeQuickGame'
import type { QuickPlayApis } from './makeQuickGame'
import { hasChoice, isPrecon, loadChoice, loadLastDeck, saveLastDeck } from './quickPlay'
import type { PlayDeck } from './quickPlay'
import { QuickPlayDialog } from './QuickPlayDialog'
import { useStartGame } from './useStartGame'

/** A page's way to start a game from a deck. */
export interface QuickPlay {
  /** Opens the dialog for `deck` (null lets the player pick one); `opener` takes the focus back when it closes. */
  play(deck: PlayDeck | null, opener: HTMLElement | null): void
  /**
   * Plays `deck` at once against the opponents of the last quick game. The first time, and for a guest without a name,
   * it opens the dialog; a game that could not be made opens it too, with the reason.
   */
  start(deck: PlayDeck, opener: HTMLElement | null): void
  /** Whether `start` makes a game without asking. */
  atOnce: boolean
  /** The deck of the last quick game when `start` can play it again without asking, else null. */
  last: PlayDeck | null
  /** The id of the deck whose game is being made, else null. */
  starting: string | null
  /** The dialog, for the page to draw. */
  dialog: ReactNode
}

interface Asked {
  key: number
  deck: PlayDeck | null
  opener: HTMLElement | null
  open: boolean
  failed: string | null
}

/** The quick-play dialog of a page and the one press that needs none, for any of its Play buttons. */
export function useQuickPlay(apis?: Partial<QuickPlayApis>): QuickPlay {
  const [asked, setAsked] = useState<Asked | null>(null)
  const [starting, setStarting] = useState<string | null>(null)
  const busy = useRef(false)
  const account = useAuth((state) => (state.status === 'signed-in' ? (state.user?.username ?? null) : null))
  const games = apis?.games ?? SHARED_APIS.games
  const precons = apis?.precons ?? SHARED_APIS.precons
  const begin = useStartGame(useMemo(() => ({ games, precons }), [games, precons]))
  const name = account ?? loadGuestName()
  const atOnce = name !== '' && hasChoice()
  // A deck of an account is nobody's to play once signed out; a precon is everybody's.
  const kept = atOnce ? loadLastDeck() : null
  const last = kept !== null && (account !== null || isPrecon(kept)) ? kept : null

  const ask = useCallback(
    (deck: PlayDeck | null, opener: HTMLElement | null, failed: string | null = null) =>
      setAsked((was) => ({ key: (was?.key ?? 0) + 1, deck, opener, open: true, failed })),
    [],
  )
  const play = useCallback((deck: PlayDeck | null, opener: HTMLElement | null) => ask(deck, opener), [ask])
  const start = useCallback(
    (deck: PlayDeck, opener: HTMLElement | null) => {
      if (busy.current) return
      if (!atOnce) {
        ask(deck, opener)
        return
      }
      busy.current = true
      setStarting(deck.id)
      saveLastDeck(deck)
      begin({ choice: loadChoice(), deck, name })
        .catch((error: unknown) => ask(deck, opener, quickFailure(error, deck)))
        .finally(() => {
          busy.current = false
          setStarting(null)
        })
    },
    [ask, atOnce, begin, name],
  )
  return {
    play,
    start,
    atOnce,
    last,
    starting,
    dialog:
      asked === null ? null : (
        <QuickPlayDialog
          key={asked.key}
          deck={asked.deck}
          open={asked.open}
          failed={asked.failed}
          apis={apis}
          returnFocus={() => (asked.opener?.isConnected === true ? asked.opener : null)}
          onCancel={() => setAsked((was) => (was === null ? null : { ...was, open: false }))}
          onClosed={() => setAsked(null)}
        />
      ),
  }
}
