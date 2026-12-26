// Goal: a pinned preview keeps the picture of the hovered one and only gains room for its text: a side panel grows by the text column where the window holds both, a tall narrow window's panel becomes a sheet from above the hand to under the top bar, a short narrow one stays as it is, and a hovered card of a question's window takes the least side panel, and the placement still keeps the wider panel off the primary answer.
import { describe, expect, it } from 'vitest'
import type { Anchor, Viewport } from './preview'
import { fitClear, panelBox } from './previewClear'
import { INFO_COLUMN_PX, INFO_SHARE, PANEL_MIN_PX, PICTURE_FLOOR, previewFit, roomyFit } from './previewFit'

const CARD: Anchor = { left: 100, top: 300, width: 60, height: 84 }
const ROOM = { info: INFO_COLUMN_PX, sheet: true }

const meets = (a: ReturnType<typeof panelBox>, b: Anchor): boolean =>
  a.left < b.left + b.width && a.right > b.left && a.top < b.top + b.height && a.bottom > b.top

describe('roomyFit', () => {
  it.each<[number, number, boolean]>([
    [1920, 1080, true],
    [1440, 900, true],
    [1400, 900, true],
    [1280, 720, true],
    [1024, 768, true],
    [700, 900, false],
  ])('a %ix%i window stands the text beside the picture: %s', (width, height, wide) => {
    const viewport: Viewport = { width, height }
    const hover = previewFit(CARD, viewport)
    const pinned = roomyFit(hover, viewport, ROOM)
    expect(pinned.picture).toBe(hover.picture)
    expect(pinned.maxHeight).toBe(hover.maxHeight)
    expect(pinned.info ?? 0).toBe(wide ? INFO_COLUMN_PX : 0)
    expect(pinned.width).toBe((hover.width ?? 0) + (wide ? INFO_COLUMN_PX : 0))
    expect(pinned.width ?? 0).toBeLessThanOrEqual(Math.max(hover.width ?? 0, width * INFO_SHARE))
  })

  it.each<[number, number]>([
    [390, 844],
    [430, 932],
    [360, 740],
  ])('a %ix%i phone gets a sheet from above the hand to under the top bar', (width, height) => {
    const viewport: Viewport = { width, height }
    const hover = previewFit(CARD, viewport)
    const pinned = roomyFit(hover, viewport, ROOM)
    expect(pinned.sheet).toBe(true)
    expect(pinned.picture).toBe(hover.picture)
    expect(pinned.dock).toBe('bottom')
    const box = panelBox(pinned, viewport)
    expect(box.top).toBe(56)
    expect(box.bottom).toBe(height - (pinned.bottom ?? 0))
    expect(pinned.maxHeight).toBeGreaterThanOrEqual(hover.maxHeight)
  })

  it('leaves a short narrow window, whose text already stands beside the picture, as it is', () => {
    const viewport: Viewport = { width: 568, height: 320 }
    const hover = previewFit(CARD, viewport)
    expect(roomyFit(hover, viewport, ROOM)).toEqual(hover)
  })

  it.each<[number, number]>([
    [1920, 1080],
    [1400, 900],
    [1280, 720],
    [1024, 768],
    [390, 844],
  ])(
    'a %ix%i window keeps the picture of a card of a question small where it stands at the side',
    (width, height) => {
      const viewport: Viewport = { width, height }
      const hover = previewFit(CARD, viewport)
      const slim = roomyFit(hover, viewport, { slim: true })
      if (hover.width === null) expect(slim).toEqual(hover)
      else expect(slim).toEqual({ ...hover, picture: PICTURE_FLOOR.side, width: PANEL_MIN_PX })
    },
  )

  it('asks nothing of a hovered preview', () => {
    const viewport: Viewport = { width: 1440, height: 900 }
    expect(roomyFit(previewFit(CARD, viewport), viewport, {})).toEqual(previewFit(CARD, viewport))
  })
})

describe('fitClear for a pinned preview', () => {
  const viewport: Viewport = { width: 1440, height: 900 }

  it.each<[string, Anchor]>([
    ['at the right, where the panel would stand', { left: 1200, top: 200, width: 160, height: 48 }],
    ['under the wider panel only', { left: 760, top: 200, width: 120, height: 48 }],
  ])('keeps the wider panel off the primary answer %s', (_where, answer) => {
    const fit = fitClear(CARD, viewport, [{ ...answer, kind: 'primary' }], [], ROOM)
    expect(fit.info).toBe(INFO_COLUMN_PX)
    expect(meets(panelBox(fit, viewport), answer)).toBe(false)
  })

  it('lets a phone sheet cover the card and the pods, never the answers', () => {
    const phone: Viewport = { width: 390, height: 844 }
    const card: Anchor = { left: 20, top: 400, width: 60, height: 84 }
    const pod: Anchor = { left: 8, top: 520, width: 374, height: 60 }
    const free = fitClear(card, phone, [{ ...pod, kind: 'pod' }], [], ROOM)
    expect(free.sheet).toBe(true)
    expect(free.maxHeight).toBe(roomyFit(previewFit(card, phone), phone, ROOM).maxHeight)
    const answer: Anchor = { left: 200, top: 620, width: 180, height: 48 }
    const kept = fitClear(card, phone, [{ ...answer, kind: 'primary' }], [], ROOM)
    expect(meets(panelBox(kept, phone), answer)).toBe(false)
  })
})

describe('the side of a pinned panel with its text column', () => {
  const viewport: Viewport = { width: 1400, height: 900 }
  const pods: Anchor[] = [
    { left: 8, top: 52, width: 168, height: 170 },
    { left: 8, top: 258, width: 168, height: 254 },
  ]
  const kept = pods.map((pod) => ({ ...pod, kind: 'pod' as const }))

  it.each<[string, Anchor, 'left' | 'right']>([
    ['a card on the right half', { left: 900, top: 400, width: 76, height: 106 }, 'left'],
    ['a card on the left half', { left: 300, top: 400, width: 76, height: 106 }, 'right'],
  ])('keeps off %s before the pods, as the board stands still', (_case, card, dock) => {
    const fit = fitClear(card, viewport, kept, [card], ROOM)
    expect(fit.dock).toBe(dock)
    expect(fit.info).toBe(INFO_COLUMN_PX)
    expect(meets(panelBox(fit, viewport), card)).toBe(false)
  })

  it('still keeps a hovered panel off its card before the pods', () => {
    const card: Anchor = { left: 900, top: 400, width: 76, height: 106 }
    expect(fitClear(card, viewport, kept, [card]).dock).toBe('left')
  })
})
