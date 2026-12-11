// Goal: the controls dock keeps one form at every window size and in every state: its body fills its cell and never measures what it holds to pick a form (nothing, a take-back, a go-back, the passing line, Full Control, a question), its head is one line that holds the Stops button alone of the pace settings and wraps only for a sentence, the pass controls stand outside the part that may scroll, and a question has the one Stops button, as an icon, on its own first line.
import { act } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { GoBackOffer, TakeBackOffer } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import type { PlayState } from '@/play/store'

const TAKE_BACK: TakeBackOffer = { player: 0, kind: 'Cast', name: 'Lightning Bolt', at: 0 }
const GO_BACK: GoBackOffer = { player: 0, step: 'Main1', active: 0, at: 0 }

const dock = () => must(document.querySelector<HTMLElement>('[data-region="controls"]'))
const body = () => must(dock().querySelector<HTMLElement>('[data-slot="dock-body"]'))
const upper = () => must(dock().querySelector<HTMLElement>('[data-slot="dock-upper"]'))

/** The states a dock passes through in a game, each a change to the table's state. */
const STATES: ReadonlyArray<[string, (state: PlayState) => Partial<PlayState>]> = [
  ['at rest', () => ({})],
  ['with a take-back', () => ({ takeBackOffer: TAKE_BACK })],
  ['with a take-back and a go-back', () => ({ takeBackOffer: TAKE_BACK, goBackOffer: GO_BACK })],
  ['passing until the end of turn', () => ({ yielding: 'EndOfTurn', pending: null })],
  ['under Full Control', () => ({ fullControl: 'Held' })],
  ['with stops held', () => ({ stops: [{ side: 'Own', step: 'Main1', keep: true }] })],
  [
    'under a question',
    (state) => {
      const hand = must(must(state.view).players[0]?.hand.cards)
      return { pending: { id: 9, decision: { player: 0, kind: { Discard: { hand, count: 1 } } } } }
    },
  ],
]

const SIZES = [
  [1280, 720],
  [1366, 768],
  [1500, 900],
  [1920, 1080],
  [2300, 840],
] as const

describe.each(SIZES)('the controls dock at %i x %i', (width, height) => {
  it.each(STATES)('keeps its form %s', (name, change) => {
    const { store } = renderTable({ options: { viewport: { width, height } } })
    const form = dock().getAttribute('data-dock-form')
    const classes = upper().className
    act(() => store.setState((state) => ({ ...state, status: 'open', phase: 'playing', ...change(state) })))
    // The body's least height is its cell's, never a measure of what it holds.
    expect(body()).toHaveClass('min-h-full')
    expect(body().getAttribute('style')).toBeNull()
    expect(dock()).toHaveAttribute('data-dock-form', form)
    expect(dock()).not.toHaveAttribute('data-tight')
    expect(upper().className).toBe(classes)
    // The pace settings are behind the Stops button alone, once: in the head, or on a question's first line.
    expect(dock().querySelectorAll('[data-slot="stops-button"]')).toHaveLength(1)
    const asked = dock().querySelector('[data-slot="decision-dock"] [data-slot="home-stops"]') !== null
    expect(asked).toBe(name === 'under a question')
    expect(upper().querySelector('[data-slot="stops-slot"] [data-slot="stops-button"]') === null).toBe(asked)
    expect(must(dock().querySelector('[data-slot="stops-button"]')).textContent === '').toBe(asked)
    for (const slot of ['stops-bar', 'full-control', 'auto-skip', 'pass-turn', 'stop-ladder'])
      expect(dock().querySelector(`[data-slot="${slot}"]`), slot).toBeNull()
  })

  it('keeps the pass controls out of the part that may scroll', () => {
    renderTable({
      options: { viewport: { width, height } },
      state: (state) => ({ ...state, takeBackOffer: TAKE_BACK }),
    })
    const primary = must(dock().querySelector('[data-slot="primary-action"]'))
    expect(upper().contains(primary)).toBe(false)
    expect(upper().className).toContain('fade-scroll')
    expect(must(dock().querySelector('[data-slot="pass-slot"]')).className).toContain('shrink-0')
  })
})

describe('the head of the dock', () => {
  it('is one line with the Stops button at its end: a take-back cuts its words and "Back to" is its icon beside it', () => {
    renderTable({
      options: { viewport: { width: 1366, height: 768 } },
      state: (state) => ({
        ...state,
        status: 'open',
        phase: 'playing',
        takeBackOffer: TAKE_BACK,
        goBackOffer: GO_BACK,
      }),
    })
    // A line that wraps only for a sentence: a request, a notice or the passing line.
    expect(upper().className).toContain('flex-row-reverse')
    expect(upper().className).not.toMatch(/(^| )flex-wrap( |$)/)
    expect(upper().className).toContain(
      'has-[[data-request],[role=status],[data-slot=take-back-waiting]]:flex-wrap',
    )
    expect(must(upper().querySelector('[data-slot="stops-slot"]')).className).toContain('-order-1')
    const takeBack = must(upper().querySelector<HTMLElement>('[data-slot="take-back"] button'))
    expect(takeBack).toHaveAttribute('title', 'Take back casting Lightning Bolt')
    expect(takeBack.className).toContain('max-w-full')
    const goBack = must(upper().querySelector<HTMLElement>('[data-slot="go-back"] button'))
    expect(goBack).toHaveAccessibleName('Back to Precombat main')
    expect(goBack).toHaveTextContent('')
  })

  it('names "Back to" in words while no take-back stands beside it', () => {
    renderTable({
      options: { viewport: { width: 1366, height: 768 } },
      state: (state) => ({ ...state, status: 'open', phase: 'playing', goBackOffer: GO_BACK }),
    })
    expect(must(upper().querySelector('[data-slot="go-back"] button'))).toHaveTextContent(
      'Back to Precombat main',
    )
  })
})
