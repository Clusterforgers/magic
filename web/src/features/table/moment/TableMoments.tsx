import { X } from 'lucide-react'
import { useEffect } from 'react'
import { useStore } from 'zustand'
import { Button } from '@/components/ui/button'
import { useReducedMotion } from '@/hooks/useReducedMotion'
import { usePlay } from '@/features/game/gameContext'
import { useSeatNamer } from '../names'
import { ownDecision } from '../prompt/ownDecision'
import { useViewport } from '../useViewport'
import { CoinFace } from './CoinFace'
import { DieFace } from './DieFace'
import { revealWidth } from './moments'
import type { CoinMoment, RevealMoment, RollMoment } from './moments'
import { RevealTile } from './RevealTile'
import { useMoments } from './store'
import { useCoinLanded } from './useCoinLanded'

/** The title line of a moment: who did it and, after a dot, which spell or ability made them. */
function Heading({ words, why, onDismiss }: { words: string; why: string | null; onDismiss(): void }) {
  return (
    <div className="flex items-start justify-between gap-3">
      <p data-slot="moment-title" className="min-w-0 text-sm">
        <span className="font-semibold">{words}</span>
        {why === null ? null : <span className="text-muted-foreground"> · {why}</span>}
      </p>
      <Button
        type="button"
        size="icon-sm"
        variant="ghost"
        aria-label="Dismiss"
        className="-mt-1 -mr-1 shrink-0"
        onClick={onDismiss}
      >
        <X aria-hidden="true" />
      </Button>
    </div>
  )
}

/**
 * Cards a player revealed, as compact tiles with their pictures and one-line names, who revealed them and why. The tiles
 * wrap and scroll inside a bounded height, so a reveal of many cards never grows past a part of the window; the rules
 * text is in the card's preview, which a hover, focus or click on a tile shows.
 */
function Reveal({
  moment,
  crowded,
  onDismiss,
}: {
  moment: RevealMoment
  crowded: boolean
  onDismiss(): void
}) {
  const seat = useSeatNamer()
  const viewport = useViewport()
  const width = revealWidth(moment.cards.length, viewport, crowded)
  const who = seat(moment.player)
  return (
    <section
      data-slot="moment"
      data-kind="reveal"
      aria-label={`${who} reveals`}
      className="pointer-events-auto max-h-[calc(100dvh-5rem)] max-w-full overflow-y-auto rounded-xl bg-popover p-3 text-popover-foreground shadow-lg ring-1 ring-foreground/15"
    >
      <Heading words={`${who} reveals`} why={moment.why} onDismiss={onDismiss} />
      <ul
        aria-label="Revealed cards"
        data-slot="moment-cards"
        className="mt-2 flex max-h-[34dvh] max-w-full flex-wrap items-start justify-center gap-2 overflow-x-hidden overflow-y-auto p-1"
      >
        {moment.cards.map((card) => (
          <RevealTile key={card.id} card={card} width={width} />
        ))}
      </ul>
    </section>
  )
}

/** A die rolled by a player: it tumbles and lands on the result, or shows the result at once under reduced motion. */
function Roll({ moment, still, onDismiss }: { moment: RollMoment; still: boolean; onDismiss(): void }) {
  const seat = useSeatNamer()
  const who = seat(moment.player)
  return (
    <section
      data-slot="moment"
      data-kind="roll"
      aria-label={`${who} rolls a d${moment.sides}`}
      className="pointer-events-auto w-fit max-w-full rounded-xl bg-popover p-3 text-popover-foreground shadow-lg ring-1 ring-foreground/15"
    >
      <Heading words={`${who} rolls a d${moment.sides}`} why={moment.why} onDismiss={onDismiss} />
      <div className="mt-1 grid place-items-center">
        <DieFace sides={moment.sides} result={moment.result} rollKey={moment.key} still={still} />
      </div>
    </section>
  )
}

/** A coin a player flipped: it turns over and lands on its side, with the call and whether it won once it has landed. */
function Coin({ moment, still, onDismiss }: { moment: CoinMoment; still: boolean; onDismiss(): void }) {
  const seat = useSeatNamer()
  const who = seat(moment.player)
  const landed = useCoinLanded(still)
  const call = moment.call
  return (
    <section
      data-slot="moment"
      data-kind="coin"
      aria-label={`${who} flips a coin`}
      className="pointer-events-auto w-fit max-w-full rounded-xl bg-popover p-3 text-popover-foreground shadow-lg ring-1 ring-foreground/15"
    >
      <Heading words={`${who} flips a coin`} why={moment.why} onDismiss={onDismiss} />
      <div className="mt-1 grid place-items-center gap-1">
        <CoinFace side={moment.side} still={still} landed={landed} />
        {call === null ? null : (
          <p data-slot="coin-call" className="text-sm text-muted-foreground">
            Called {call.side.toLowerCase()}
            {landed ? (
              <>
                {' · '}
                <span className="font-semibold text-foreground">{call.won ? 'wins' : 'loses'}</span>
              </>
            ) : null}
          </p>
        )}
      </div>
    </section>
  )
}

/**
 * What every seat is shown for a moment: the cards a player revealed, large, a die a player rolled, landing on its
 * result, and a coin a player flipped, landing on its side. They stand at the top of the table for `momentMs`, never
 * take the pointer outside their own panel (the table stays playable under them), and go with a click on Dismiss or
 * Escape. While a window with a question is open (`waiting`) none lies over it, and a reveal of the very cards the
 * question offers ends, the window having shown them. Under reduced motion nothing moves. The log says the same in
 * words, so this is a way to see it, not the only one.
 */
export function TableMoments({ waiting = false }: { waiting?: boolean }) {
  const moments = useMoments()
  const items = useStore(moments.store, (state) => state.items)
  const reduced = useReducedMotion()
  const offered = usePlay((state) => {
    const kind = ownDecision(state)?.decision.kind
    return typeof kind === 'object' && 'ChooseCards' in kind ? kind.ChooseCards.from : null
  })
  useEffect(() => {
    if (!waiting || offered === null) return
    for (const moment of items)
      if (moment.kind === 'reveal' && moment.cards.every((card) => offered.includes(card.id)))
        moments.dismiss(moment.key)
  }, [waiting, offered, items, moments])
  const open = items.length > 0 && !waiting
  useEffect(() => {
    if (!open) return undefined
    const close = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') moments.clear()
    }
    document.addEventListener('keydown', close)
    return () => document.removeEventListener('keydown', close)
  }, [open, moments])
  if (!open) return null
  return (
    <div
      data-slot="moments"
      className="pointer-events-none fixed inset-x-2 top-14 z-[55] flex flex-wrap items-start justify-center gap-3"
    >
      {items.map((moment) =>
        moment.kind === 'reveal' ? (
          <Reveal
            key={moment.key}
            moment={moment}
            crowded={items.length > 1}
            onDismiss={() => moments.dismiss(moment.key)}
          />
        ) : moment.kind === 'coin' ? (
          <Coin
            key={moment.key}
            moment={moment}
            still={reduced}
            onDismiss={() => moments.dismiss(moment.key)}
          />
        ) : (
          <Roll
            key={moment.key}
            moment={moment}
            still={reduced}
            onDismiss={() => moments.dismiss(moment.key)}
          />
        ),
      )}
    </div>
  )
}
