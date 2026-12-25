import { anchor } from '@/features/learn/anchors'
import { useLayoutEffect, useRef, useState } from 'react'
import type { RefObject } from 'react'
import { createPortal } from 'react-dom'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import { useSeatNamer } from '../../names'
import { OpeningStatus } from '../../OpeningStatus'
import { OwnAdvice } from '../../TeamConsult'
import { useOpeningOverlay, useOverlayRoom } from '../choiceOverlay'
import { decidingText, mulliganText, othersDeciding, shortMulliganText } from '../mulliganText'
import { KeyHint } from '../KeyHint'
import { usePrompt } from '../PromptContext'
import { OpeningHand, openingHandIds } from '../OpeningHand'
import { openingCardPx } from '../openingCard'
import { PromptLayout } from '../PromptLayout'
import { useDecisionHome } from '../useDecisionHome'
import { usePromptKeys } from '../usePromptKeys'
import { CHOICE_OVER, useRootMark } from '../../useRootMark'
import type { PromptComponent } from '../types'

/**
 * The height in px the floating panel takes beside its row of cards (padding, sentence, answers, status), in steps of
 * 8 px; 0 until it is drawn. The cards get only the rest of the room, so the panel never scrolls its answers over the
 * sentence.
 */
function usePanelRest(panel: RefObject<HTMLElement | null>, host: HTMLElement | null): number {
  const [rest, setRest] = useState(0)
  useLayoutEffect(() => {
    const element = panel.current
    if (element === null || host === null) return undefined
    const measure = (): void => {
      const row = element.querySelector<HTMLElement>('[data-slot="opening-hand"]')
      const style = getComputedStyle(element)
      const borders = (parseFloat(style.borderTopWidth) || 0) + (parseFloat(style.borderBottomWidth) || 0)
      const next = Math.ceil((element.scrollHeight + borders - (row?.offsetHeight ?? 0)) / 8) * 8
      setRest((before) => (before === next ? before : next))
    }
    measure()
    if (typeof ResizeObserver !== 'function') return undefined
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    for (const child of element.children) observer.observe(child)
    return () => observer.disconnect()
  }, [panel, host])
  return rest
}

/**
 * Mulligan: keep the opening hand or take a mulligan. On a phone the hand is a row of cards among the band's choices (`OpeningHand`); the sentence says what a
 * mulligan costs and how many were taken, and a short line left of the answers names the other seats still deciding, in
 * place of the strip's list of every seat (`promptBand.css`). Where the table floats
 * the decision (every table off a phone, `useOpeningOverlay`) it stands centred over the whole table (`openingPlace`), the opponents dimmed: the hand in
 * one row of large cards, then the sentence and the buttons, then every seat's progress. K keeps and M takes a new hand.
 */
export const MulliganPrompt: PromptComponent<'Mulligan'> = ({ options }) => {
  const { answer, name: decision, id } = usePrompt()
  const name = useSeatNamer()
  const others = usePlay(useShallow(othersDeciding))
  const host = useOpeningOverlay()
  useRootMark(CHOICE_OVER, host !== null)
  const { home } = useDecisionHome()
  const room = useOverlayRoom()
  const cards = usePlay(useShallow(openingHandIds))
  const floating = host !== null
  const panel = useRef<HTMLDivElement>(null)
  const rest = usePanelRest(panel, host)
  const waiting = others.length === 0 ? '' : decidingText(others.map(name))
  // Three answers fill a phone's row.
  const told = !floating && (home === 'bar' ? (options.r115_powders ?? []).length === 0 : others.length > 0)
  const keep = (): void => void answer({ Mulligan: 'Keep' })
  const again = (): void => void answer({ Mulligan: 'Mulligan' })
  usePromptKeys(options.can_mulligan ? { k: keep, m: again } : { k: keep })
  const buttons = (
    <>
      <Button className="h-10 px-4" aria-keyshortcuts="K" {...anchor('opening.keep')} onClick={keep}>
        Keep
        <KeyHint>K</KeyHint>
      </Button>
      <Button
        variant="outline"
        className="h-10 px-4"
        disabled={!options.can_mulligan}
        aria-keyshortcuts="M"
        {...anchor('opening.mulligan')}
        onClick={again}
      >
        Mulligan
        <KeyHint>M</KeyHint>
      </Button>
      {(options.r115_powders ?? []).slice(0, 1).map((powder) => (
        // Serum Powder: the whole hand is exiled and as many drawn, and the same question is asked of the new hand.
        <Button
          key={powder}
          variant="outline"
          className="h-10 px-4"
          title="Exile all the cards from your hand, then draw that many"
          onClick={() => answer({ Mulligan: { R115ExileHand: powder } })}
        >
          Exile hand and draw
        </Button>
      ))}
      <OwnAdvice />
      {!told ? null : (
        // Beside the answers on their row, cut with an ellipsis where it is long: whole in its tooltip. A phone keeps its
        // place once everybody has decided, so the answers never move under the finger.
        <p
          data-slot="mulligan-waiting"
          title={waiting}
          className="min-w-0 truncate text-sm text-muted-foreground"
        >
          {waiting}
        </p>
      )}
    </>
  )
  if (host === null) {
    const docked = home === 'bar' || home === 'dock'
    return (
      // A phone's hand dock shows the hand being judged: the bar (on its side the dock) holds the question and the answers alone.
      <PromptLayout
        text={docked ? shortMulliganText(options) : mulliganText(options)}
        choices={docked ? undefined : <OpeningHand />}
      >
        {buttons}
      </PromptLayout>
    )
  }
  // The centred panel holds the hand and its answers, one set: the dock keeps its pass controls.
  return (
    <>
      {createPortal(
        <div
          data-slot="choice-overlay"
          data-decision={decision}
          data-decision-id={id}
          data-opening=""
          ref={panel}
          className="plaque flex max-h-full max-w-full flex-col items-center gap-3 overflow-y-auto rounded-xl border-2 border-brass p-4 text-center shadow-e3 [&_[data-slot=prompt-actions]]:justify-center [&_[data-slot=prompt-actions]]:bg-transparent"
        >
          <OpeningHand card={openingCardPx(room, cards.length, rest)} />
          {/*
        The sentence beside the answers, on a width of its own: the cards get the height a line of answers would take,
        and their size never changes how the sentence wraps (`usePanelRest`).
      */}
          <div className="grid w-[80ch] max-w-full grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-1 text-left [&>[data-slot=prompt-title]]:col-span-2 [&>[data-slot=prompt-title]]:text-center">
            <PromptLayout here text={mulliganText(options)}>
              {buttons}
            </PromptLayout>
          </div>
          <OpeningStatus floating />
        </div>,
        host,
      )}
    </>
  )
}
