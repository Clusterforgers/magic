import { useContext, useEffect } from 'react'
import { useStore } from 'zustand'
import { usePlay } from '@/features/game/gameContext'
import { playedSeat } from '@/play/store'
import { holdTipStore, holdTipTold, tellHoldTip } from './holdTip'
import { TableOptionsContext, TOUR_BY_DEFAULT } from './tableOptions'
import { tourSeen, tourStore } from './tour/tourStore'

/**
 * "Hold a card to read it" on the free part of a phone's first dock line, told once in a browser after the table tour
 * and gone with the first card held. It takes no press and no room: any other thing of the line stands in its place.
 */
export function HoldTip() {
  const told = useStore(holdTipStore, (state) => state.told)
  const touring = useStore(tourStore, (state) => state.step !== null)
  const playing = usePlay((state) => playedSeat(state) !== null && state.view?.stage === 'Turns')
  const auto = useContext(TableOptionsContext).tour ?? TOUR_BY_DEFAULT
  useEffect(() => {
    // A browser under automation is no new player; a mouse reads a card by resting on it.
    if (!auto || !playing || touring || navigator.webdriver || !tourSeen() || holdTipTold()) return
    if (window.matchMedia('(pointer: coarse)').matches) tellHoldTip()
  }, [auto, playing, touring])
  if (!told || !playing) return null
  return (
    <p
      data-slot="hold-tip"
      className="pointer-events-none me-auto min-w-0 in-[[data-slot=dock-upper]:has(:is([data-slot=take-back-slot],[data-slot=go-back-slot],[data-slot=yield-slot]):not(:empty))]:hidden flex-[1_1_0] text-xs leading-4 text-muted-foreground"
    >
      Hold a card to read it and see its commands.
    </p>
  )
}
