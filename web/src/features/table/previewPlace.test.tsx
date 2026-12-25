//! Goal: a card preview, hovered or pinned, finds empty room beside the cards of the boards at its full size where there is some, and a hovered one keeps its side until a mark comes under it.
import { renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Anchor, Viewport } from './preview'
import { boxOf, fitClear, meets, panelBox } from './previewClear'
import type { ClearBox } from './previewClear'
import { previewFit } from './previewFit'
import { usePreviewFit } from './previewPlace'

const rect = (left: number, top: number, right: number, bottom: number): Anchor => ({
  left,
  top,
  width: right - left,
  height: bottom - top,
})

describe('fitClear beside the board cards', () => {
  const view: Viewport = { width: 1873, height: 1047 }
  // A creature row at the left of the board under a strip that owes no decision, and the hand dock and controls under it.
  const card = rect(380, 470, 600, 780)
  const clear = [rect(0, 880, 1050, 1047), rect(1050, 880, 1560, 1047)]

  it('stands over empty room at full size where the natural panel would cover cards', () => {
    // The card shown in a row in the middle: the natural right panel lies over the last card, the left one is empty.
    const shown = rect(600, 470, 820, 780)
    const cards = [shown, rect(830, 470, 1050, 780), rect(1400, 470, 1600, 690)]
    const base = previewFit(shown, view)
    expect(cards.some((each) => meets(panelBox(base, view), boxOf(each)))).toBe(true)
    const fit = fitClear(shown, view, clear, cards)
    expect(cards.some((each) => meets(panelBox(fit, view), boxOf(each)))).toBe(false)
    expect(clear.some((each) => meets(panelBox(fit, view), boxOf(each)))).toBe(false)
    expect(fit.picture).toBe(base.picture)
    expect(fit.width).toBe(base.width)
  })

  it('stands as it would without cards where no empty room holds the full size', () => {
    const wall = Array.from({ length: 8 }, (_, at) => rect(184 + at * 210, 64, 384 + at * 210, 870))
    expect(fitClear(card, view, clear, wall)).toEqual(fitClear(card, view, clear))
  })
})

describe('a hovered preview', () => {
  const side = (from: 'left' | 'right'): ClearBox => {
    const left = from === 'left' ? 0 : window.innerWidth - 300
    return { left, top: 0, width: 300, height: window.innerHeight, kind: 'answer' }
  }

  it.each([
    ['stays as the answers go', [], false],
    ['stays as answers come on the other side', [side('right')], false],
    ['leaves for an answer that comes under it', [side('left')], true],
  ])('%s', (_, next, moves) => {
    const target = { id: 1, anchor: rect(600, 200, 700, 340), pinned: false }
    const { result, rerender } = renderHook(({ clear }) => usePreviewFit(target, clear), {
      initialProps: { clear: [side('right')] },
    })
    expect(result.current.dock).toBe('left')
    rerender({ clear: next })
    expect(result.current.dock).toBe(moves ? 'right' : 'left')
  })

  it('finds its place anew for another card', () => {
    const at = (id: number) => ({ id, anchor: rect(100, 200, 200, 340), pinned: false })
    const { result, rerender } = renderHook(({ target, clear }) => usePreviewFit(target, clear), {
      initialProps: { target: at(1), clear: [side('right')] },
    })
    const first = result.current.dock
    rerender({ target: at(2), clear: [] })
    expect([first, result.current.dock]).toEqual(['left', 'right'])
  })
})
