import { useCallback, useLayoutEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import type { Viewport } from '../layout'
import { ChoiceOverlayContext, OverlayPlaceContext, guessRoom, roomOf } from './choiceOverlay'

/**
 * Holds the overlay's state for the table under it: its element, who holds it open and its room. It stands under the
 * table's own component, so a choice that opens redraws what reads the overlay and not the boards beside it.
 */
export function ChoiceOverlayProvider({
  phone,
  viewport,
  opening = false,
  every = phone,
  small = phone,
  children,
}: {
  phone: boolean
  viewport: Viewport
  /** The opening-hand decision may float in the overlay; never on a phone. */
  opening?: boolean
  every?: boolean
  /** The table has a phone's low room, upright or on its side: its cards take a phone's sizes and the whole room. */
  small?: boolean
  children: ReactNode
}) {
  const [host, setHost] = useState<HTMLElement | null>(null)
  const [holders, setHolders] = useState(0)
  const [measured, setMeasured] = useState<{ width: number; height: number } | null>(null)
  const claim = useCallback(() => {
    setHolders((count) => count + 1)
    return () => setHolders((count) => count - 1)
  }, [])
  const open = holders > 0
  // The element is hidden while closed and has no size then; it is followed while open.
  useLayoutEffect(() => {
    if (host === null || !open) return
    const measure = (): void =>
      setMeasured((before) => {
        const next = roomOf(host)
        return before?.width === next?.width && before?.height === next?.height ? before : next
      })
    measure()
    if (typeof ResizeObserver !== 'function') return
    const observer = new ResizeObserver(measure)
    observer.observe(host)
    return () => observer.disconnect()
  }, [host, open])
  const room = useMemo(
    () => (measured === null ? guessRoom(viewport, small) : { ...measured, phone: small }),
    [measured, viewport, small],
  )
  const value = useMemo(
    () => ({ host, phone, every, room, claim, open, opening: opening && !phone, attach: setHost }),
    [host, phone, every, room, claim, open, opening],
  )
  const floating = opening && !phone && open
  const place = useMemo(() => ({ phone, floats: opening && !phone, floating }), [phone, opening, floating])
  return (
    <OverlayPlaceContext value={place}>
      <ChoiceOverlayContext value={value}>{children}</ChoiceOverlayContext>
    </OverlayPlaceContext>
  )
}
