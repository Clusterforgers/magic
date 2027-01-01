import { anchor } from '@/features/learn/anchors'
import { useLayoutEffect, useRef } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { Pill } from '@/components/Pill'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { useSeatNamer, useViewerSeat } from './names'
import { isYourTurn, turnLeft, turnParty, turnTeammate } from './selectors'
import { PhaseTag } from './turn/PhaseTag'
import { usePhase } from './turn/usePhase'
import { useIsReplay } from './tableOptions'
import { badgeParts, badgeText, badgeTitle, piecesThatFit, restPieces } from './turnText'

// Whole class names, so Tailwind can see them. The phase's colour fills the badge on your turn and tints it on another's.
const ON_PHASE = {
  you: 'w-auto rounded-l-none border-2 border-phase border-l-on-phase/30 bg-phase leading-6 text-on-phase',
  them: 'w-auto rounded-l-none border-2 border-phase border-l-phase/40 bg-phase-soft leading-6 text-foreground',
}

/** The party's seats from their joined form, which a shallow selector compares as one string. */
const partySeats = (joined: string): number[] => (joined === '' ? [] : joined.split(',').map(Number))

/** Whose turn it is; a long name ends early in a crowded bar beside the open column, before a button leaves it. */
const WHO = 'max-w-48 min-w-0 truncate sm:group-data-crowded/bar:@max-[72rem]/bar:max-w-32'

/**
 * Measures the words against the badge's room and drops whole pieces, never half a word. The badge may grow to the width
 * of all its words, so its room follows from the bar and never from what is dropped. The fit is written to the elements
 * and is no state: a new step costs the table one commit (`updateProfile.test.tsx`).
 */
function useBadgeFit(pieces: readonly string[]) {
  const badge = useRef<HTMLDivElement>(null)
  const sizer = useRef<HTMLSpanElement>(null)
  const rest = useRef<HTMLSpanElement>(null)
  const words = pieces.join('')
  useLayoutEffect(() => {
    const box = badge.current
    const ruler = sizer.current
    const pill = box?.querySelector<HTMLElement>('[data-slot="pill"]') ?? null
    if (box === null || ruler === null || pill === null) return undefined
    const measure = (): void => {
      const [who = 0, ...widths] = [...ruler.children].map((part) => part.getBoundingClientRect().width)
      const style = getComputedStyle(pill)
      const edges = [style.paddingLeft, style.paddingRight, style.borderLeftWidth, style.borderRightWidth]
      const frame =
        pill.getBoundingClientRect().left -
        box.getBoundingClientRect().left +
        edges.reduce((sum, edge) => sum + (Number.parseFloat(edge) || 0), 0)
      box.style.setProperty('--turn-who', `${Math.ceil(frame + who)}px`)
      const all = frame + who + widths.reduce((sum, width) => sum + width, 0)
      const kept = piecesThatFit(
        restPieces(words),
        widths,
        box.getBoundingClientRect().width - frame - who + 0.5,
      )
      box.style.maxWidth = all > frame ? `${Math.ceil(all)}px` : ''
      for (const [at, piece] of [...(rest.current?.children ?? [])].entries()) {
        piece.classList.toggle('sr-only', kept[at] === false)
        piece.toggleAttribute('data-dropped', kept[at] === false)
      }
    }
    if (typeof ResizeObserver === 'undefined') {
      measure()
      return undefined
    }
    // The observer tells the first sizes in the same frame, after the layout and before the paint. Asking for them here
    // would force a layout of the whole table inside every commit that names a step.
    const watch = new ResizeObserver(measure)
    watch.observe(box)
    // The phase tag before the words, which gains its name on some screens, takes its room from a badge at its full width.
    for (const part of box.children) watch.observe(part)
    return () => watch.disconnect()
  }, [words])
  return { badge, sizer, rest }
}

/**
 * Whose turn it is and in which step, always in the top bar: "Your turn · Round 3 · Precombat main", "Bo's turn · Round 3 ·
 * Declare blockers" (the turn number is in its tooltip and in `data-turn`), and what the game is doing before and after
 * its turns ("Opening hands"). During the turns the phase's icon and name stand at its left in the phase's colour (`PhaseTag`): filled for your own turn, tinted for another's.
 * A replay names every turn in the third person and tints it, whatever seat it is seen from, as its strip does.
 * `narrow`: a boss fight's phase pill stands beside it, so on a phone the icon and then the pill's words leave their room to whose turn it is.
 * Where the bar has no room for every word the round goes first and then the step (`useBadgeFit`), each whole.
 * The heading of the table's moment, plain text and not a live region; `data-slot="banner"` is where scripts read it.
 */
export function TurnBadge({ narrow = false }: { narrow?: boolean }) {
  const name = useSeatNamer()
  const input = usePlay(
    useShallow((state) => ({
      stage: state.view?.stage ?? 'PreGame',
      turn: state.view?.turn.number ?? 0,
      round: state.view?.turn.round ?? 0,
      active: state.view?.turn.active ?? 0,
      step: state.view?.turn.step ?? 'Untap',
      left: turnLeft(state),
      controlledBy: state.view?.turn.controlled_by,
      teammate: turnTeammate(state),
      party: turnParty(state).join(','),
    })),
  )
  const replay = useIsReplay()
  const viewer = useViewerSeat()
  const seat = replay ? null : viewer
  const yours = usePlay(isYourTurn) && !replay
  const phase = usePhase()
  const { who, rest } = badgeParts(badgeText({ ...input, party: partySeats(input.party) }, seat, name))
  const pieces = restPieces(rest)
  const { badge, sizer, rest: restBox } = useBadgeFit(pieces)
  return (
    // It takes whose turn it is first and grows into the free room for the rest, up to all its words, before the room
    // of the turn banner (`TurnBanner`) does; with no `min-w-0`
    // it never shrinks below whose turn it is, so the phase pill and the round and step give way first. On a phone whose
    // turn it is gives way too, last of all, so the buttons after it stay in the window.
    <div
      ref={badge}
      data-slot="turn-badge"
      {...anchor('turn.badge')}
      className={cn(
        'relative flex h-7 max-w-max grow-[999] basis-0 items-center max-sm:min-w-0',
        // Beside a phase pill, which falls to its icon first, whose turn it is keeps its words up to a long name
        // and to the room the bar's buttons leave it.
        narrow && 'max-sm:min-w-[min(var(--turn-who,0px),9rem,calc(100vw-17rem))]',
      )}
    >
      {phase === null ? null : <PhaseTag phase={phase} yours={yours} narrow={narrow} />}
      <h2
        data-slot="banner"
        data-your-turn={yours || undefined}
        data-left={input.left || undefined}
        data-turn={input.turn}
        data-round={input.round}
        className="max-sm:min-w-0"
      >
        <Pill
          data-themed={phase === null ? undefined : ''}
          title={badgeTitle({ ...input, party: partySeats(input.party) })}
          className={cn(
            // A grid whose second column may fall to nothing: a squeeze takes the round and step, never whose turn it is.
            'grid h-7 max-w-full grid-cols-[minmax(min-content,auto)_minmax(0,max-content)] justify-start gap-0 px-3 text-sm max-sm:flex max-sm:px-2',
            phase !== null && ON_PHASE[yours ? 'you' : 'them'],
            narrow && 'max-sm:rounded-l-full max-sm:border-l-phase',
          )}
        >
          <span data-slot="turn-who" className={WHO}>
            {who}
          </span>
          {rest === '' ? null : (
            <span ref={restBox} data-slot="turn-rest" className="min-w-0 overflow-hidden whitespace-pre">
              {pieces.map((piece) => (
                <span key={piece}>{piece}</span>
              ))}
            </span>
          )}
        </Pill>
      </h2>
      {/* The same words at their full width, unseen: what the badge measures its pieces by. */}
      <span
        ref={sizer}
        aria-hidden="true"
        className="pointer-events-none invisible absolute top-0 left-0 flex h-0 w-max overflow-hidden text-sm font-medium whitespace-pre"
      >
        {[who, ...pieces].map((piece, at) => (
          <span key={piece} className={at === 0 ? WHO : undefined}>
            {piece}
          </span>
        ))}
      </span>
    </div>
  )
}
