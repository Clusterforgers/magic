import { GO_BACK, WATCHED_NOTICE } from './later'
import { HoldTip } from './HoldTip'
import { memo, createContext, useContext, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { ArrowUpRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { useAsker } from './prompt/detail/useAsker'
import { kindKey } from './prompt/detail/asking'
import { answersInDock } from './prompt/home'
import { focusAnswers } from './prompt/homeKeys'
import { KeyHint } from './prompt/KeyHint'
import { ownDecision } from './prompt/ownDecision'
import { HomeSlotsContext, useDecisionHome } from './prompt/useDecisionHome'
import { DockFormContext, useDockForm } from './dockLayout'
import type { DockForm } from './dockLayout'
import { OverlayPlaceContext } from './prompt/choiceOverlay'
import { PassingNote } from './PassingNote'
import { StackNote } from './StackNote'
import { StopsDock } from './stops/StopsDock'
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
 * comes and goes by itself (the seat's "Undo" and "Back to" buttons, a request of the table, the line that says
 * the server is passing for this seat). Off a phone the body fills its cell, the hand row's height, and has one form:
 * the head, a priority sentence and the pass controls fit the lowest cell, so a line that comes or goes moves nothing.
 * It grows upwards over the corner of your board only for a decision that needs more. The pass controls never scroll or
 * leave the dock: the head gives way first.
 */
export const ControlsDock = memo(function ControlsDock() {
  const phone = useContext(HomeSlotsContext)?.phone === true
  // A phone's dock is other elements: it is mounted anew, so what watches the dock's parts watches the new ones.
  return <Dock key={phone ? 'phone' : 'desk'} />
})

function Dock() {
  const setSlot = useContext(SetSlotContext)
  const homes = useContext(HomeSlotsContext)
  const upper = useRef<HTMLDivElement>(null)
  useEdgeFade(upper)
  const phone = homes?.phone === true
  const { home } = useDecisionHome()
  const kind = usePlay((state) => {
    const own = ownDecision(state)
    return own === null ? '' : kindKey(own.decision.kind)
  })
  const form = useDockForm()
  // A request to the table takes a phone's line alone while it lasts: the stops and the Stack chip give way.
  const requested = usePlay((state) =>
    state.goBackRequest !== null ? 'goBack' : state.takeBackRequest !== null ? 'takeBack' : null,
  )
  const lineTaken = phone ? requested : null
  // A question other than priority answered here has the Stops button on its own first line (`PromptLayout`), so it
  // costs the dock no line.
  const floats = useContext(OverlayPlaceContext).floats
  const asking = usePlay((state) => {
    const own = ownDecision(state)
    // Where the opening hand answers in its centred panel the dock keeps its head.
    return own !== null && !('Priority' in own.decision.kind) && !('Mulligan' in own.decision.kind && floats)
  })
  const folded = asking && home !== 'panel' && home !== 'card'
  const upperZone = (
    <div
      ref={upper}
      data-slot="dock-upper"
      hidden={phone && asking}
      className={cn(
        'fade-scroll flex min-h-0 max-w-full shrink items-center gap-1.5 empty:hidden',
        // "Stop passing" stands whole over the longest question: in a low window the dock grows for it instead.
        'has-[[data-slot=yield-indicator]]:shrink-0',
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
          // Beside a take-back it is its icon alone, which gives that button the room.
          phone && 'flex-[1_1_8rem] [&_button]:max-w-full [:not(:empty)+&]:flex-none',
          lineTaken === 'goBack' && 'flex-[1_1_auto]',
          lineTaken === 'takeBack' && 'hidden',
        )}
      >
        <GO_BACK.Part />
      </div>
      <div data-slot="yield-slot" className="max-w-full min-w-0 empty:hidden">
        <YieldIndicator />
      </div>
      {lineTaken === null ? <WATCHED_NOTICE.Part /> : null}
      {phone && lineTaken === null ? <HoldTip /> : null}
      {phone && lineTaken === null ? <PassingNote /> : null}
      {phone ? (
        <div
          ref={homes?.setBarLead}
          data-slot="bar-lead-slot"
          className={cn(
            'min-w-0 flex-[1_1_8rem] empty:hidden',
            // The way back of a spell just cast takes the place of the sentence, which a reader still hears.
            'in-[[data-slot=dock-upper]:has(:is([data-slot=take-back-slot],[data-slot=go-back-slot],[data-slot=yield-slot]):not(:empty))]:sr-only',
            lineTaken !== null && 'sr-only',
          )}
        />
      ) : null}
      {homes?.small === true && !phone && !asking ? (
        // The way back of what the seat just did keeps its words whole, and the strip shows the stack.
        <div className="contents in-[[data-slot=dock-upper]:has(:is([data-slot=take-back-slot],[data-slot=go-back-slot],[data-slot=yield-slot]):not(:empty))]:hidden">
          <StackNote beside />
        </div>
      ) : null}
      {/* Before the stops: the stack's chip comes and goes with a question, and the button at the end stays where it is. */}
      {phone ? (
        <div
          ref={homes?.setBarLine}
          data-slot="bar-stack-slot"
          className={lineTaken === null ? 'contents' : 'hidden'}
        />
      ) : null}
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
    </div>
  )
  const lower = (
    <>
      {home === 'panel' && !answersInDock(kind) ? <AnswerJump /> : null}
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
          phone ? 'mt-auto flex-nowrap' : 'flex-wrap',
        )}
      />
    </>
  )
  // On a phone the dock is the decision bar under the hand: the take-backs and stops on a line, the decision, the
  // pass controls; one height in every prompt and between prompts. The stops keep the top line while nothing is asked, so
  // a late tap for the button in the corner opens nothing.
  if (phone)
    return (
      <section
        aria-label="Pass controls"
        data-region="controls"
        data-keep-clear="answers"
        data-phone
        className="flex min-h-0 min-w-0 flex-col items-stretch gap-1 overflow-hidden border-t px-2.5 py-1.5 dock"
      >
        {upperZone}
        {asking || lineTaken !== null ? null : <StackNote />}
        {lower}
      </section>
    )
  return (
    // The cell keeps the hand row's height in every prompt. Its body is at least that high and grows upwards over the
    // corner of your board when a decision needs more, so a short window cuts nothing off.
    <section
      aria-label="Pass controls"
      data-region="controls"
      data-keep-clear="answers"
      data-dock-form={form}
      className="relative min-h-0 min-w-0"
    >
      <div
        data-slot="dock-body"
        className="absolute inset-x-0 bottom-0 flex max-h-[70dvh] min-h-full flex-col [@media(max-height:560px)]:has-[[data-slot=yield-indicator]]:max-h-[85dvh] items-end gap-1 overflow-hidden dock-body px-2 py-1.5 dock"
      >
        {upperZone}
        {lower}
      </div>
    </section>
  )
}

/**
 * While the Stack panel is the home, the dock points there and takes the focus there (A): a quiet line without a frame,
 * so it is not read as one of the answers.
 */
function AnswerJump() {
  const asker = useAsker()
  const name = asker === null || asker.shown === '' ? 'the asking card' : asker.shown
  return (
    <Button
      variant="ghost"
      data-slot="answer-jump"
      aria-keyshortcuts="A"
      onClick={() => void focusAnswers()}
      className="min-h-11 max-w-full min-w-0 shrink-0 gap-1.5 px-2 text-xs font-normal text-muted-foreground"
    >
      <span className="sr-only">Answer under {name} </span>
      <span className="first-letter:uppercase">in the Stack panel</span>
      <KeyHint>A</KeyHint>
      <ArrowUpRight aria-hidden="true" className="size-3.5 shrink-0" />
    </Button>
  )
}
