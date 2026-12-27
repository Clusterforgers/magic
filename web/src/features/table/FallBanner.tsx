/**
 * The band that says another player is out of the game and what put them out ("Di fell to Bo's attack for 10"), hung
 * under the top bar where every player sees it, whichever board they look at. It draws only for a batch, never for a
 * snapshot, reads the public view alone, takes no pointer and is for the eye (`aria-hidden`); a polite live region says
 * the same. The viewer's own fall and the last one of a game have a screen of their own.
 */
import { useEffect, useRef, useState } from 'react'
import { useGame } from '@/features/game/gameContext'
import { describeLoss } from '@/features/game/outcome'
import type { PlayerId, PlayerView } from '@/protocol/generated'
import { batchBetween } from './fx/batch'
import { useVoicedNamer, useViewerSeat } from './names'
import type { SeatNamer } from './names'
import { sentenceCase, speak } from './speech'
import { useCueOptions } from './turn/useTurnFeed'

/** How long the band stands: time to read one line. */
export const FALL_BANNER_MS = 3500

/** The lines for the seats that are out in `after` and were in the game in `before`, but for the viewer. */
export function fallsBetween(
  before: readonly PlayerView[],
  after: readonly PlayerView[],
  viewer: PlayerId | null,
  name: SeatNamer,
): string[] {
  const playing = new Set(before.filter((player) => player.lost === null).map((player) => player.seat))
  return after.flatMap((player) =>
    player.lost === null || !playing.has(player.seat) || player.seat === viewer
      ? []
      : [
          sentenceCase(
            speak(
              `${name(player.seat)} ${describeLoss(player.lost, player.fall, { seat: player.seat, name })}`,
            ),
          ),
        ],
  )
}

export function FallBanner() {
  const { on, slow } = useCueOptions()
  const { session } = useGame()
  const name = useVoicedNamer()
  const viewer = useViewerSeat()
  const latest = useRef({ name, viewer })
  useEffect(() => {
    latest.current = { name, viewer }
  })
  const [lines, setLines] = useState<readonly string[]>([])
  useEffect(() => {
    if (!on) return undefined
    return session.store.subscribe((next, prev) => {
      const step = batchBetween(prev, next)
      if (step === null || step.after.view.result !== null) return
      const falls = fallsBetween(
        step.before.view.players,
        step.after.view.players,
        latest.current.viewer,
        latest.current.name,
      )
      if (falls.length > 0) setLines(falls)
    })
  }, [on, session])
  useEffect(() => {
    if (lines.length === 0) return undefined
    const timer = setTimeout(() => setLines([]), FALL_BANNER_MS * slow)
    return () => clearTimeout(timer)
  }, [lines, slow])
  if (!on) return null
  return (
    <>
      <p data-slot="fall-announcement" aria-live="polite" aria-atomic="true" className="sr-only">
        {lines.join('. ')}
      </p>
      {lines.length === 0 ? null : (
        // Below the band of a turn or a boss's phase, which may come with it.
        <div
          aria-hidden="true"
          data-slot="fall-banner"
          className="pointer-events-none transition-opacity duration-200 starting:opacity-0 absolute inset-x-0 top-full z-20 mx-auto mt-11 w-fit max-w-[calc(100%-1rem)] rounded-xl border-2 border-destructive bg-raised px-3 py-1 text-center text-foreground shadow-e2"
        >
          {lines.map((line) => (
            <p key={line} className="text-base leading-6 font-semibold text-pretty">
              {line}
            </p>
          ))}
        </div>
      )}
    </>
  )
}
