import { anchor } from '@/features/learn/anchors'
import {
  Children,
  Fragment,
  isValidElement,
  useContext,
  useDeferredValue,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import { createPortal } from 'react-dom'
import type { ReactNode, RefObject } from 'react'
import { ChevronDown, ChevronUp } from 'lucide-react'
import { useGame } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { focusQuietly } from '../pointerRest'
import { SideContext } from '../sideContext'
import { DECISION_LABEL } from '../turnText'
import type { DecisionName } from '../turnText'
import { GenericAnswers } from './GenericAnswers'
import { usePrompt } from './PromptContext'
import { useGenericOffer } from './useGenericOffer'
import { isClamped } from './promptBand'
import { AskerChip } from './detail/AskerChip'
import { AskedQuote } from './detail/AskedQuote'
import { detailKind } from './detail/asking'
import { useAsker } from './detail/useAsker'
import { ChoiceOverlayContext, useWindowHost } from './choiceOverlay'
import { CardBox } from './CardBox'
import { StepChips } from './StepChips'
import { useHomeKeys } from './homeKeys'
import { isTyping } from './usePromptKeys'
import { clockKind } from './clockText'
import { answersInDock, askedByCard } from './home'
import type { Home } from './home'
import { ResponseClock } from './ResponseClock'
import { StopsDock } from '../stops/StopsDock'
import { HomeSlotsContext, useDecisionHome } from './useDecisionHome'
import { PickOnBoardContext, usePickOnBoard, usePickOnBoardHost } from './pickOnBoard'
import { PickOnBoardButton } from './PickOnBoardButton'
import { SymbolText } from '../SymbolText'

/** The coach's anchors of a decision's home: its question and its primary answer. */
const QUESTION = anchor('ask.question')
const PRIMARY = anchor('ask.primary')['data-coach']

/** A polite live region whose words arrive after it is in the page, which is when screen readers announce them. */
function LiveText({
  children,
  className,
  id,
  textRef,
  coach = false,
}: {
  children: ReactNode
  className?: string
  id?: string
  textRef?: RefObject<HTMLParagraphElement | null>
  /** The question of a decision in its home: the coach's `ask.question` anchor. */
  coach?: boolean
}) {
  // The first render has no words; the deferred one that follows has them.
  const words = useDeferredValue(children, null)
  return (
    <p
      ref={textRef}
      id={id}
      data-slot="prompt-text"
      {...(coach ? QUESTION : {})}
      // The preview covers the sentence only where no place at full size leaves it clear (`fitClear`).
      data-keep-clear="text"
      aria-live="polite"
      aria-atomic="true"
      className={cn('text-sm font-medium', className)}
    >
      {typeof words === 'string' ? <SymbolText text={words} /> : words}
    </p>
  )
}
/** Follows whether `ref`'s text is cut by its clamp, as the band and the words change. */
function useClamped(ref: RefObject<HTMLElement | null>, open: boolean): boolean {
  const [clamped, setClamped] = useState(false)
  useLayoutEffect(() => {
    const box = ref.current
    if (box === null || open) return undefined
    const check = (): void => setClamped(isClamped(box))
    check()
    const observer = typeof ResizeObserver === 'function' ? new ResizeObserver(check) : null
    observer?.observe(box)
    const words = typeof MutationObserver === 'function' ? new MutationObserver(check) : null
    words?.observe(box, { childList: true, characterData: true, subtree: true })
    return () => {
      observer?.disconnect()
      words?.disconnect()
    }
  }, [ref, open])
  return clamped
}

/**
 * The sentence of the band: one line (three beside choices, `promptBand.css`), cut with an ellipsis where it does not
 * fit, and a button that opens it whole. The live region holds every word, so a screen reader hears the whole sentence.
 */
function Sentence({
  text,
  quiet = false,
  capital = false,
  coach = false,
  aside = null,
}: {
  text: ReactNode
  quiet?: boolean
  /** What stands on the rest of the sentence's line (a phone's bar quotes the asked clause there). */
  aside?: ReactNode
  /** The words start after a name that is not drawn: the first letter in view is drawn as a capital. */
  capital?: boolean
  /** The question of a decision in its home: the coach's `ask.question` anchor. */
  coach?: boolean
}) {
  const [open, setOpen] = useState(false)
  const words = useRef<HTMLParagraphElement>(null)
  const clamped = useClamped(words, open)
  const id = useId()
  return (
    <div
      data-slot="prompt-sentence"
      data-open={open || undefined}
      data-quiet={quiet || undefined}
      className={cn('flex min-w-0 items-start gap-1', quiet && 'sr-only')}
    >
      <LiveText
        coach={coach}
        id={id}
        textRef={words}
        className={cn(
          'min-w-0 flex-1',
          open ? null : 'prompt-sentence-clamp',
          capital && 'first-letter:uppercase',
          // Read aloud and not drawn: the words themselves take no room either.
          quiet && 'sr-only',
        )}
      >
        {text}
      </LiveText>
      {quiet ? null : aside}
      {/* A sentence that is not drawn has nothing to open: a reader hears all of it. */}
      {(clamped || open) && !quiet ? (
        <button
          type="button"
          data-slot="prompt-expand"
          aria-expanded={open}
          aria-controls={id}
          aria-label={open ? 'Show less' : 'Show the whole sentence'}
          onClick={() => setOpen((was) => !was)}
          className="-my-0.5 shrink-0 rounded-sm p-0.5 text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
        >
          {open ? (
            <ChevronUp aria-hidden="true" className="size-4" />
          ) : (
            <ChevronDown aria-hidden="true" className="size-4" />
          )}
        </button>
      ) : null}
    </div>
  )
}

/**
 * `text` without the asker's name at its start ("Grizzly Bears: Draw a card?"), which the chip beside it shows: the
 * name stays for a screen reader, and the sentence draws its first letter as a capital (`Sentence`'s `lead`).
 */
function withoutAsker(text: ReactNode, name: string): ReactNode {
  if (name === '') return text
  const lead = `${name}: `
  if (typeof text === 'string') {
    if (!text.startsWith(lead)) return <SymbolText text={text} />
    return (
      <>
        <span className="sr-only">{lead}</span>
        <SymbolText text={text.slice(lead.length)} />
      </>
    )
  }
  if (isValidElement<{ children?: ReactNode }>(text) && text.type === Fragment) {
    const [first, ...others] = Children.toArray(text.props.children)
    return (
      <>
        {withoutAsker(first, name)}
        {others}
      </>
    )
  }
  return text
}

/** Props of `PromptLayout`. */
export interface PromptLayoutProps {
  /** What the player may do now, in plain words; announced when it changes. */
  text: ReactNode
  /** The answers (buttons and their notes), the primary one first: the home draws them from its right end leftward. */
  children?: ReactNode
  /**
   * What the player chooses among (cards, modes, a list): in a window over the boards at a table (`home.ts`,
   * `detailPlace`), under the question elsewhere.
   */
  choices?: ReactNode
  /** The choices are short (a number, a few options): they stand beside the question in every home. */
  inline?: boolean
  /** A short reading between the question and the answers: a run's place, what a payment still owes; a compact prompt draws it as the line under its row (the combat total), or at the end of the last line of answers where Stops stands beside the sentence. */
  meter?: ReactNode
  /** The meter says what the sentence says (a payment's symbols): the sentence is read aloud and not drawn. */
  quiet?: boolean
  /** What is being done with the asking card, over its name on the chip ("Casting", "Plainscycling"). */
  doing?: string | undefined
  /** The chip that leads the dock or bar for a decision no one card asks (the triggers to order): in place of the asker's. */
  lead?: ReactNode
  /** The choices are cards that open their own window (`CardChoices`). */
  folded?: boolean
  /** The choices are pictures of cards: their window stands in the middle of the boards, as wide as they are. */
  cards?: boolean
  /** One row: the sentence and the controls side by side (the combat prompts). */
  compact?: boolean
  /** Drawn where it is called (the opening hand's centred panel), not in the home; the home holds its own answers. */
  here?: boolean
}

/** Where the choices of a prompt go in its home. */
type ChoicesAt = 'home' | 'window' | 'own' | 'sheet' | 'none'

/** Where `PromptLayout`'s choices stand for a decision of `name` in `home`. */
function choicesAt(name: string, home: Home | null, inline: boolean, folded: boolean): ChoicesAt {
  if (home === null || home === 'panel' || home === 'card' || inline) return 'home'
  // Cards decide their own window (`CardChoices`); a payment's sources are pressed on the board, its list is the panel's.
  if (folded) return 'own'
  if (name === 'PayMana') return home === 'bar' ? 'sheet' : 'none'
  return 'window'
}

/**
 * The window a list or trays stand in: a list at the boards' lower right corner, cards in their middle, a bottom sheet
 * on a phone. Off a phone its foot takes the question and the answers (`useDecisionHome`); a phone keeps them in its
 * bar. View table (V) puts it away.
 */
function DecisionWindow({
  children,
  name,
  phone,
  cards,
}: {
  children: ReactNode
  name: string
  phone: boolean
  /** Its choices are pictures of cards: it stands in the middle, as wide as they are. */
  cards: boolean
}) {
  const { id } = usePrompt()
  const foot = useContext(ChoiceOverlayContext)?.setFoot
  const pick = usePickOnBoard(true)
  const hidden = pick?.hidden === true
  // Escape hides a window that has nothing to cancel; with a Cancel among its answers Escape presses that (`undo.ts`).
  const hide = useRef(pick?.flip)
  useLayoutEffect(() => {
    hide.current = pick?.flip
  })
  useEffect(() => {
    if (hidden) return undefined
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.repeat || event.defaultPrevented || isTyping(event.target)) return
      if (document.querySelector('[data-slot="prompt-actions"] [data-slot="undo"]') !== null) return
      event.preventDefault()
      hide.current?.()
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [hidden])
  return (
    <div
      data-slot="decision-window"
      data-decision={name}
      data-decision-id={id}
      data-cards={cards || undefined}
      data-peek={hidden || undefined}
      hidden={hidden}
      className={cn(
        'plaque flex max-h-full flex-col gap-2 overflow-hidden rounded-xl border-2 border-brass p-3 shadow-e3',
        phone
          ? 'w-full self-end rounded-b-none'
          : cards
            ? 'max-h-[94%] w-fit max-w-[92%] min-w-[min(100%,34rem)]'
            : 'ms-auto w-[min(36rem,100%)] self-end',
      )}
    >
      {phone && pick !== null ? (
        <div className="flex shrink-0 justify-end">
          <PickOnBoardButton pick={pick} />
        </div>
      ) : null}
      <div
        data-slot="prompt-choices"
        className="fade-scroll grid min-h-0 content-start gap-2 overflow-y-auto"
      >
        {children}
      </div>
      {phone || hidden ? null : <div ref={foot} data-slot="window-foot" className="window-foot" />}
    </div>
  )
}

/**
 * The box a decision's line is drawn into: one element for the whole life of the prompt, which moves between the dock
 * and the foot of a window as that opens and is put away, so the line keeps its state, and a control its focus.
 */
function useHomeBox(target: HTMLElement | null): HTMLElement {
  const [box] = useState(() => {
    const made = document.createElement('div')
    made.dataset['slot'] = 'home-box'
    made.style.display = 'contents'
    return made
  })
  // The control of the line that has the focus: a window that is put away drops it before the line has moved.
  const held = useRef<HTMLElement | null>(null)
  useEffect(() => {
    const follow = (event: Event): void => {
      const at = event.target
      held.current = at instanceof HTMLElement && box.contains(at) ? at : null
    }
    document.addEventListener('focusin', follow)
    document.addEventListener('pointerdown', follow)
    return () => {
      document.removeEventListener('focusin', follow)
      document.removeEventListener('pointerdown', follow)
    }
  }, [box])
  useLayoutEffect(() => {
    if (target === null) return
    const focused = held.current
    const free = document.activeElement === document.body || box.contains(document.activeElement)
    target.append(box)
    if (free && focused !== null && box.contains(focused)) focusQuietly(focused)
  }, [box, target])
  useLayoutEffect(() => () => box.remove(), [box])
  return box
}

/**
 * Puts the coach's `ask.primary` anchor on the home's primary answer (the first of its answers) and keeps it there as
 * the answers change; a ref callback, so it needs no state.
 */
function markPrimary(home: HTMLElement | null): (() => void) | undefined {
  if (home === null || typeof MutationObserver !== 'function') return undefined
  const mark = (): void => {
    const primary = home.querySelector('[data-slot="prompt-actions"] > button')
    for (const old of home.querySelectorAll(`[data-coach="${PRIMARY}"]`))
      if (old !== primary) old.removeAttribute('data-coach')
    if (primary !== null && !primary.hasAttribute('data-coach')) primary.setAttribute('data-coach', PRIMARY)
  }
  mark()
  const watch = new MutationObserver(mark)
  watch.observe(home, { childList: true, subtree: true })
  return () => watch.disconnect()
}

/** A phone's bar: the chip that opens the stack sheet, with how many items are on the stack. */
function BarStack({
  count,
  onOpen,
  into,
}: {
  count: number
  onOpen: () => void
  /** The element it is drawn into instead of the bar's own first line. */
  into: HTMLElement | null
}) {
  const chip = (
    <button
      type="button"
      data-slot="bar-stack"
      onClick={onOpen}
      className="inline-flex h-8 items-center gap-1 rounded-md border px-2 text-xs font-medium text-muted-foreground outline-primary focus-visible:outline-2 pointer-coarse:h-11"
    >
      Stack {count}
      <ChevronUp aria-hidden="true" className="size-3.5" />
    </button>
  )
  return into === null ? chip : createPortal(chip, into)
}

/**
 * The shape every prompt shares: the decision's name for a screen reader, the asking chip, the live question, the
 * reading, the choices, the clock and the answers. At a table they are drawn into the decision's home (`useDecisionHome`:
 * the controls dock, the foot of a window over the boards, a phone's bar), which keeps the prompt's state wherever it
 * stands; outside a table (a test of one prompt) they stand where they are called.
 */
export function PromptLayout({
  text,
  children,
  choices,
  inline = false,
  compact = false,
  meter,
  quiet = false,
  lead,
  doing,
  folded = false,
  cards = false,
  here = false,
}: PromptLayoutProps) {
  const { id, name, decision } = usePrompt()
  const { session } = useGame()
  const { home: found, element, card } = useDecisionHome()
  const slots = useContext(HomeSlotsContext)
  const box = useHomeBox(here ? null : element)
  const home = here ? null : found
  const side = useContext(SideContext)
  const at = choicesAt(name, home, inline, folded)
  useHomeKeys(home !== null, askedByCard(name))
  const windowHost = useWindowHost(at === 'window' && hasContent(choices))
  // A card choice picked on the table hides its overlay; Show choices then stands with the answers (`pickOnBoard.ts`).
  const pick = usePickOnBoardHost()
  const asker = useAsker()
  const stepped = (usePrompt().asking?.steps ?? []).length > 0
  const named = detailKind(name) && asker !== null && asker.shown !== ''
  // The chip leads the dock and the bar; in the panel the asking card stands above. Either way it names the asker.
  // A payment keeps its chip in the panel too: it says what is being done ("Casting", "Plainscycling").
  const chip = (home !== 'panel' || name === 'PayMana') && named
  const title = (
    <p data-slot="prompt-title" className="sr-only">
      Your decision: {Object.hasOwn(DECISION_LABEL, name) ? DECISION_LABEL[name as DecisionName] : name}
    </p>
  )
  // A phone's bar and the dock have no line to spare under a combat declaration: Stops stands beside its sentence,
  // and the combat total takes the room the last line of answers leaves (a line of its own only when it needs more).
  const stopsBeside = home === 'bar' || home === 'dock'
  const meterBySteps = home === 'bar' && stepped && quiet
  const meterBeside = compact && stopsBeside && hasContent(meter)
  const answers =
    children === undefined ? null : (
      <div
        data-slot="prompt-actions"
        data-keep-clear="answers"
        // Sticky to the foot of a home that scrolls (the panel), so the answers stay in view.
        className="prompt-answers sticky bottom-0 z-10 empty:hidden"
      >
        {children}
        {pick.value.hidden || (home !== 'bar' && pick.offered) ? (
          <PickOnBoardButton pick={pick.value} />
        ) : null}
        {meterBeside ? (
          // Last in a row-reverse wrap: the far end of the last line of answers.
          <div data-slot="combat-meter" className="order-last flex min-w-0 flex-[1_1_auto]">
            {meter}
          </div>
        ) : null}
      </div>
    )
  // A payment is pressed on the table and paid where the pass button stands; its details stay under the asking card.
  const answersDock = home === 'panel' && answersInDock(name) ? (slots?.dock ?? null) : null
  const clock = <ResponseClock id={id} kind={clockKind(decision.kind)} compact />
  // A question other than priority takes the head line of the dock or bar: the Stops button stays one press away on
  // the question's first line.
  const stops =
    (home === 'dock' || home === 'bar') && name !== 'Priority' ? (
      <div data-slot="home-stops">
        <StopsDock compact={home === 'dock'} />
      </div>
    ) : null
  const body = compact ? (
    <>
      {title}
      <div data-slot="combat-bar" className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
        <LiveText coach={home !== null} className="min-w-0 flex-1 basis-44">
          {text}
        </LiveText>
        {stopsBeside ? stops : null}
        {answers}
        {meterBeside || !hasContent(meter) ? null : (
          <div data-slot="combat-meter" className="flex min-w-0 basis-full">
            {meter}
          </div>
        )}
      </div>
      {clock}
      {stopsBeside ? null : stops}
    </>
  ) : (
    <>
      {title}
      {chip ? <AskerChip doing={doing} /> : home === 'panel' ? null : (lead ?? null)}
      {stops}
      {home === 'bar' && side !== null ? (
        <BarStack
          count={side.counts.stack}
          onOpen={() => side.activate('stack')}
          // Priority keeps the line of take-backs and stops above it: the chip stands there, so the bar loses no row.
          into={name === 'Priority' ? (slots?.barLine ?? null) : null}
        />
      ) : null}
      {/* A phone's bar has one line for the steps and what a payment is made of. */}
      <StepChips>{meterBySteps ? meter : null}</StepChips>
      <Sentence
        text={named && home !== null ? withoutAsker(text, asker.shown) : text}
        quiet={quiet && side !== null}
        capital={named && home !== null}
        coach={home !== null}
        // A phone's bar has no line for the quote: it takes the rest of the question's line.
        aside={chip && home === 'bar' && !stepped ? <AskedQuote where="bar" /> : null}
      />
      {/* The dock and a window draw no card: the asked clause is quoted. */}
      {chip && (home === 'dock' || home === 'window') ? <AskedQuote where="line" /> : null}
      {hasContent(meter) && !meterBySteps ? (
        <div data-slot="prompt-meter" className="flex min-w-0 flex-wrap items-center gap-2 empty:hidden">
          {meter}
        </div>
      ) : null}
      {!hasContent(choices) || at === 'none' ? null : at === 'sheet' ? (
        side === null || side.detail === null ? null : (
          createPortal(
            <div data-slot="prompt-choices" data-detail="" className="grid min-w-0 content-start gap-2">
              {choices}
            </div>,
            side.detail,
          )
        )
      ) : at === 'window' ? (
        windowHost === null ? null : (
          createPortal(
            <DecisionWindow name={name} phone={home === 'bar'} cards={cards}>
              {choices}
            </DecisionWindow>,
            windowHost,
          )
        )
      ) : (
        <div
          data-slot="prompt-choices"
          data-detail={home === 'panel' && !inline ? '' : undefined}
          data-inline={inline || undefined}
          data-own={at === 'own' || undefined}
          className={cn(
            'min-w-0 empty:hidden',
            inline ? 'flex flex-wrap items-center gap-2' : 'grid content-start gap-2',
          )}
        >
          {choices}
        </div>
      )}
      {answersDock === null ? (
        <>
          {clock}
          {answers}
        </>
      ) : (
        createPortal(
          <div
            data-slot="dock-answers"
            data-decision={name}
            data-decision-id={id}
            className="decision-home [&_button]:min-h-11"
            ref={markPrimary}
          >
            {clock}
            {answers}
          </div>,
          answersDock,
        )
      )}
    </>
  )
  const provided = <PickOnBoardContext value={pick.value}>{body}</PickOnBoardContext>
  if (home === null) {
    return here ? (
      provided
    ) : (
      <div data-slot="decision-line" data-decision={name} data-decision-id={id} className="grid gap-2">
        {provided}
      </div>
    )
  }
  const line = (
    <div
      data-slot="decision-line"
      data-decision={name}
      data-decision-id={id}
      data-home={home}
      // The preview keeps off the home where it can; it covers the question and the answers last.
      data-keep-clear="soft"
      data-compact={compact || undefined}
      {...anchor('ask')}
      className="decision-home"
      ref={markPrimary}
    >
      {provided}
    </div>
  )
  if (card !== null)
    return (
      <CardBox key={id} card={card} session={session}>
        {line}
      </CardBox>
    )
  return element === null ? null : createPortal(line, box)
}

/** Whether a prompt part draws anything. */
function hasContent(part: ReactNode): boolean {
  return part !== undefined && part !== null && part !== false
}

const UNSUPPORTED = 'This decision is not supported in the UI yet'

/**
 * The prompt of a decision kind the interface has no prompt for (and of a kind it does not know): it says so and
 * offers the answers any decision has (`genericChoices`), so a player is never left without a button.
 */
export function UnsupportedPrompt() {
  const offer = useGenericOffer()
  return (
    <PromptLayout
      text={offer.choices.length === 0 ? UNSUPPORTED : `${UNSUPPORTED}. Choose an answer to go on.`}
    >
      <GenericAnswers offer={offer} />
    </PromptLayout>
  )
}
