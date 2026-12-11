// Goal: the card preview draws its picture at the width `previewFit` gives the window (its box set through `--card-w` and `--card-h`), on the side the fit names with the lines under the picture on a tall window and beside it on a short one, keeps the picture sharp at the `normal` size, and once pinned on a wide window stands its text in a column beside the same picture, as tall as the picture, with Close in the head that stays while the lines scroll; on a phone the pinned panel is a sheet over the hand.
import { cleanup, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { ASPECT, INFO_COLUMN_PX, PANEL_PADDING_PX, PICTURE_FLOOR, previewFit } from './previewFit'

const original = { width: window.innerWidth, height: window.innerHeight }

function resize(width: number, height: number): void {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height })
}

beforeEach(() => resize(1440, 900))
afterEach(() => resize(original.width, original.height))

/** Hovers the first card of the opponent at a box on the screen and gives back the preview and the card box it drew. */
async function hovered(at: DOMRect, pin = false) {
  const { container, user } = renderTable({ seats: 2 })
  const card = must(
    container.querySelector<HTMLElement>('[data-battlefield-seat="1"] button[data-object-id]'),
  )
  card.getBoundingClientRect = () => at
  if (pin) await user.click(card)
  else await user.hover(card)
  const preview = screen.getByTestId('card-preview')
  return { preview, box: must(preview.querySelector<HTMLElement>('[data-slot="preview-card"]')) }
}

describe('the preview picture', () => {
  it.each([
    [1440, 900, new DOMRect(100, 300, 60, 84), 'right'],
    [1440, 900, new DOMRect(1300, 300, 60, 84), 'left'],
    [1920, 1080, new DOMRect(100, 300, 60, 84), 'right'],
    [1280, 720, new DOMRect(100, 300, 60, 84), 'right'],
  ] as const)(
    'is drawn at the fit of a %ix%i window for a card at %j (docked %s)',
    async (w, h, at, dock) => {
      resize(w, h)
      const fit = previewFit(
        { left: at.left, top: at.top, width: at.width, height: at.height },
        { width: w, height: h },
      )
      const { preview, box } = await hovered(at)
      expect(fit.dock).toBe(dock)
      expect(preview).toHaveAttribute('data-dock', dock)
      expect(preview).toHaveAttribute('data-picture', String(fit.picture))
      expect(fit.picture).toBeGreaterThan(PICTURE_FLOOR.side)
      expect(box.style.getPropertyValue('--card-w')).toBe(`${fit.picture}px`)
      expect(box.style.getPropertyValue('--card-h')).toBe(`${(fit.picture * 7) / 5}px`)
      expect(preview.style.width).toBe(`${fit.width}px`)
      expect(preview.style.maxHeight).toBe(`${fit.maxHeight}px`)
      expect(preview.style.top).toBe('64px')
    },
  )

  it('stands the lines under the picture, which is centred, on a phone, above the hand dock for a card at the top', async () => {
    resize(390, 844)
    const { preview, box } = await hovered(new DOMRect(20, 100, 60, 84))
    expect(preview).toHaveAttribute('data-dock', 'bottom')
    expect(preview).not.toHaveClass('flex')
    expect(preview.style.bottom).toBe('143px')
    expect(Number(preview.dataset.picture)).toBeGreaterThan(PICTURE_FLOOR.narrow)
    expect(must(box.parentElement)).toHaveClass('mx-auto')
  })

  it('keeps the old size with the text beside the picture in a narrow, short window', async () => {
    resize(568, 320)
    const { preview } = await hovered(new DOMRect(20, 100, 60, 84))
    expect(preview).toHaveClass('flex')
    expect(preview).toHaveAttribute('data-picture', String(PICTURE_FLOOR.narrow))
  })

  it('asks for the normal picture at any width, never the large one', async () => {
    const { preview } = await hovered(new DOMRect(100, 300, 60, 84))
    const sources = [...preview.querySelectorAll('img')].map((image) => image.getAttribute('src') ?? '')
    expect(sources.every((src) => src.endsWith('/normal'))).toBe(true)
  })

  it.each([
    [1440, 900],
    [1920, 1080],
    [1280, 720],
  ] as const)(
    'pinned on a %ix%i window, keeps the picture of the hovered panel and stands the text beside it',
    async (w, h) => {
      resize(w, h)
      const at = new DOMRect(100, 300, 60, 84)
      const fit = previewFit(
        { left: at.left, top: at.top, width: at.width, height: at.height },
        { width: w, height: h },
      )
      const { preview, box } = await hovered(at, true)
      expect(preview).toHaveAttribute('data-layout', 'wide')
      expect(preview).toHaveAttribute('data-picture', String(fit.picture))
      expect(box.style.getPropertyValue('--card-w')).toBe(`${fit.picture}px`)
      expect(preview.style.width).toBe(`${(fit.width ?? 0) + INFO_COLUMN_PX}px`)
      // As tall as its picture whatever the card says, so it never changes size.
      const high = Math.min(fit.maxHeight, Math.ceil(fit.picture * ASPECT) + PANEL_PADDING_PX)
      expect(preview.style.height).toBe(`${high}px`)
      expect(preview).toHaveClass('overflow-hidden')
      const details = within(preview).getByRole('region', { name: 'Card details' })
      expect(details).toHaveClass('overflow-y-auto')
      expect(details).toHaveAttribute('tabindex', '0')
      const head = must(screen.getByRole('button', { name: 'Close preview' }).parentElement)
      expect(head).toHaveClass('sticky', 'top-0')
      expect(details).toContainElement(head)
    },
  )

  it('pinned on a phone, is a sheet over the hand with the same picture and Close in a head that stays', async () => {
    resize(390, 844)
    const at = new DOMRect(20, 100, 60, 84)
    const hover = await hovered(at)
    const picture = hover.preview.dataset.picture
    cleanup()
    const { preview } = await hovered(at, true)
    expect(preview).toHaveAttribute('data-layout', 'sheet')
    expect(preview).toHaveAttribute('data-dock', 'bottom')
    expect(preview.dataset.picture).toBe(picture)
    expect(preview.style.bottom).toBe('143px')
    expect(preview.style.maxHeight).toBe(`${844 - 143 - 56}px`)
    expect(preview).toHaveClass('overflow-y-auto')
    expect(must(screen.getByRole('button', { name: 'Close preview' }).parentElement)).toHaveClass('sticky')
  })
})
