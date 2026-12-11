import { createContext, useContext, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { ArrowUpRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { useAsker } from './prompt/detail/useAsker'
import { focusAnswers } from './prompt/homeKeys'
import { KeyHint } from './prompt/KeyHint'
import { ownDecision } from './prompt/ownDecision'
import { HomeSlotsContext, useDecisionHome } from './prompt/useDecisionHome'
import { DockFormContext, useDockForm } from './dockLayout'
import { DOCK_DECISION_PX } from './dockNotch'
import type { DockForm } from './dockLayout'
import { StopsDock } from './stops/StopsDock'
import { GoBackControl } from './GoBackControl'
import { TakeBackControls } from './TakeBackControls'
import { useEdgeFade } from './useEdgeFade'
import { YieldIndicator } from './YieldIndicator'

// `undefined`: no dock around, controls draw where they are. `null`: the dock is there but not in the page yet.
const SlotContext = createContext<HTMLElement | null | undefined>(undefined)
const SetSlotContext = createContext<(element: HTMLElement | null) => void>(() => undefined)

/**
 * Lets the pass controls of a prompt draw inside the controls dock, wherever the prompt itself sits. `form` says how
 * much the dock writes (`DockForm`).
 */
export function ControlsSlotProvider({ children, form = 'full' }: { children: ReactNode; form?: DockForm }) {
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  return (
    <SetSlotContext value={setSlot}>
      <SlotContext value={slot}>
        <DockFormContext value={form}>{children}</DockFormContext>
      </SlotContext>
    </SetSlotContext>
  )
}

/**
 * Draws `children` in the controls dock when the table has one, else where it is called. The children stay part of
 * the prompt (its state, its keys, its context); only their place in the page is the dock's.
 */
export function InControlsDock({ children }: { children: ReactNode }) {
  const slot = useContext(SlotContext)
  if (slot === undefined) return <>{children}</>
  return slot === null ? null : createPortal(children, slot)
}

/**
 * The controls dock at the bottom right. Its focus is the foot: the decision's sentence and, in the corner, the pass
 * controls of a Priority prompt ("End turn", the menu of other ways to pass, "Resolve all" in place of "End turn" over
 * a stack of two or more, then the primary button: "Next: Combat", "Resolve Lightning Bolt"). Its head is one quiet
 * line: the "Stops" button, which opens every pace setting (`StopsDock`), at the right edge, and to its left what
 * comes and goes by itself (the seat's "Take back" and "Back to" buttons, a request of the table, the line that says
 * the server is passing for this seat). Off a phone the body keeps one height (`DOCK_DECISION_PX`, or the hand row
 * where that is taller) in every prompt and between prompts, so a line that comes or goes moves nothing; it grows
 * upwards only for a decision that needs more. The pass controls never scroll or leave the dock: the head gives way
 * first.
 */
export function ControlsDock() {
  const phone = useContext(HomeSlotsContext)?.phone === true
  // A phone's dock is other elements: it is mounted anew, so what watches the dock's parts watches the new ones.
  return <Dock key={phone ? 'phone' : 'desk'} />
}

function Dock() {
  const setSlot = useContext(SetSlotContext)
  const homes = useContext(HomeSlotsContext)
  const upper = useRef<HTMLDivElement>(null)
  useEdgeFade(upper)
  const phone = homes?.phone === true
  const { home } = useDecisionHome()
  const form = useDockForm()
  // A request to the table takes a phone's line alone while it lasts: the stops and the Stack chip give way.
  const requested = usePlay((state) =>
    state.goBackRequest !== null ? 'goBack' : state.takeBackRequest !== null ? 'takeBack' : null,
  )
  const lineTaken = phone ? requested : null
  // On a phone a question other than priority answered in the bar takes the line: its home holds the Stops button.
  const asking = usePlay((state) => {
    const own = ownDecision(state)
    return own !== null && !('Priority' in own.decision.kind)
  })
  const folded = phone && asking && home !== 'panel'
  const upperZone = (
    <div
      ref={upper}
      data-slot="dock-upper"
      hidden={phone && asking}
      className={cn(
        'fade-scroll flex min-h-0 max-w-full shrink items-center gap-1.5 empty:hidden',
        phone
          ? 'flex-wrap content-end justify-end'
          : // One line: the Stops button keeps the right edge and the buttons to its left cut their words short. A
            // sentence (a request of the table, a notice, the passing line) takes the lines it needs under it.
            'mb-auto w-full flex-row-reverse content-start justify-start has-[[data-request],[role=status],[data-slot=take-back-waiting]]:flex-wrap',
      )}
    >
      {/* On a phone the take-backs give way on their line, so the stops and the Stack chip stand beside them. */}
      <div
        data-slot="take-back-slot"
        className={cn(
          'max-w-full min-w-0 empty:hidden',
          phone && 'flex-[1_1_8rem] [&_button]:max-w-full',
          lineTaken === 'goBack' && 'hidden',
        )}
      >
        <TakeBackControls />
      </div>
      <div
        data-slot="go-back-slot"
        className={cn(
          'max-w-full min-w-0 empty:hidden',
          phone && 'flex-[0_1_auto] [&_button]:max-w-full',
          lineTaken === 'goBack' && 'flex-[1_1_auto]',
          lineTaken === 'takeBack' && 'hidden',
        )}
      >
        <GoBackControl />
      </div>
      <div data-slot="yield-slot" className="max-w-full min-w-0 empty:hidden">
        <YieldIndicator />
      </div>
      <div
        data-slot="stops-slot"
        className={cn(
          'flex max-w-full items-center justify-end empty:hidden',
          !phone && '-order-1 shrink-0',
          lineTaken !== null && 'hidden',
        )}
      >
        {folded ? null : <StopsDock />}
      </div>
      {phone ? (
        <div
          ref={homes?.setBarLine}
          data-slot="bar-stack-slot"
          className={lineTaken === null ? 'contents' : 'hidden'}
        />
      ) : null}
    </div>
  )
  const lower = (
    <>
      {home === 'panel' ? <AnswerJump /> : null}
      <div
        ref={homes === null ? undefined : phone ? homes.setBar : homes.setDock}
        data-slot={phone ? 'decision-bar' : 'decision-dock'}
        className={cn('w-full min-w-0 empty:hidden', phone ? 'min-h-0 flex-1 overflow-hidden' : 'shrink-0')}
      />
      <div
        ref={setSlot}
        data-slot="pass-slot"
        className={cn(
          'flex w-full shrink-0 items-center justify-end gap-2 empty:hidden',
          phone ? 'flex-nowrap' : 'flex-wrap',
        )}
      />
    </>
  )
  // On a phone the dock is the decision bar under the hand: the take-backs and stops on a line, the decision, the
  // pass controls; one height in every prompt and between prompts.
  if (phone)
    return (
      <section
        aria-label="Pass controls"
        data-region="controls"
        data-keep-clear="answers"
        data-phone
        className="flex min-h-0 min-w-0 flex-col items-stretch justify-end gap-1 overflow-hidden border-t px-2.5 py-1.5 dock"
      >
        {upperZone}
        {lower}
      </section>
    )
  return (
    // The cell keeps the hand row's height. The body stands on its foot and reaches over the corner of your board to
    // its resting height, the same in every prompt; a decision that needs more grows it further up.
    <section
      aria-label="Pass controls"
      data-region="controls"
      data-keep-clear="answers"
      data-dock-form={form}
      className="relative min-h-0 min-w-0"
    >
      <div
        data-slot="dock-body"
        style={{ minHeight: `max(100%, ${DOCK_DECISION_PX}px)` }}
        className="absolute inset-x-0 bottom-0 flex max-h-[70dvh] flex-col items-end gap-1.5 overflow-hidden dock-body px-2.5 pt-1.5 pb-2 dock"
      >
        {upperZone}
        {lower}
      </div>
    </section>
  )
}

/** While the Stack panel is the home, the dock says where to answer and takes the focus there (A). */
function AnswerJump() {
  const asker = useAsker()
  const name = asker === null || asker.shown === '' ? 'the asking card' : asker.shown
  return (
    <Button
      variant="outline"
      data-slot="answer-jump"
      aria-keyshortcuts="A"
      onClick={() => void focusAnswers()}
      className="h-auto min-h-11 w-full min-w-0 shrink-0 justify-end gap-1 py-1 font-normal whitespace-normal"
    >
      <span className="min-w-0 text-right leading-4 line-clamp-2">
        Answer under {name} in the Stack panel
      </span>
      <KeyHint>A</KeyHint>
      <ArrowUpRight aria-hidden="true" className="size-4 shrink-0" />
    </Button>
  )
}
