import { useCallback, useState } from 'react'
import type { ReactNode } from 'react'
import type { PlayDeck } from './quickPlay'
import { QuickPlayDialog } from './QuickPlayDialog'
import type { QuickPlayApis } from './QuickPlayDialog'

/** A page's way to start a game from a deck. */
export interface QuickPlay {
  /** Opens the dialog for `deck` (null lets the player pick one); `opener` takes the focus back when it closes. */
  play(deck: PlayDeck | null, opener: HTMLElement | null): void
  /** The dialog, for the page to draw. */
  dialog: ReactNode
}

/** The quick-play dialog of a page, opened by any of its Play buttons. */
export function useQuickPlay(apis?: Partial<QuickPlayApis>): QuickPlay {
  const [asked, setAsked] = useState<{
    key: number
    deck: PlayDeck | null
    opener: HTMLElement | null
    open: boolean
  } | null>(null)
  const play = useCallback(
    (deck: PlayDeck | null, opener: HTMLElement | null) =>
      setAsked((was) => ({ key: (was?.key ?? 0) + 1, deck, opener, open: true })),
    [],
  )
  return {
    play,
    dialog:
      asked === null ? null : (
        <QuickPlayDialog
          key={asked.key}
          deck={asked.deck}
          open={asked.open}
          apis={apis}
          returnFocus={() => (asked.opener?.isConnected === true ? asked.opener : null)}
          onCancel={() => setAsked((was) => (was === null ? null : { ...was, open: false }))}
          onClosed={() => setAsked(null)}
        />
      ),
  }
}
