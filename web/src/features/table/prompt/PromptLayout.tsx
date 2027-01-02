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
import { Button } from '@/components/ui/button'
import { useGame } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import { SideContext } from '../sideContext'
import { DECISION_LABEL } from '../turnText'
import type { DecisionName } from '../turnText'
import { GenericAnswers } from './GenericAnswers'
import { usePrompt } from './PromptContext'
import { useGenericOffer } from './useGenericOffer'
import { isClamped } from './promptBand'
import { AskerChip } from './detail/AskerChip'
import { AskedQuote } from './detail/AskedQuote'
import { detailKind, seenWords } from './detail/asking'
import { useAsker } from './detail/useAsker'
import { useWindowHost } from './choiceOverlay'
import { CardBox } from './CardBox'
import { SameAnswer } from './SameAnswer'
import { StepChips } from './StepChips'
import { KeyHint } from './KeyHint'
import { useHomeKeys } from './homeKeys'
import { isTyping, usePromptKeys } from './usePromptKeys'
import { clockKind } from './clockText'
import { answersInDock, askedByCard } from './home'
import type { Home } from './home'
import { ResponseClock } from './ResponseClock'
import { StopsDock } from '../stops/StopsDock'
import { useStackWords } from '../StackNote'
import { HomeSlotsContext, useDecisionHome } from './useDecisionHome'
import { PickOnBoardContext, usePickOnBoardHost } from './pickOnBoard'
import { PickOnBoardButton } from './PickOnBoardButton'
import { SymbolText } from '../SymbolText'
import { CHOICE_OVER, useRootMark } from '../useRootMark'
import { useDockStand } from '../dockNotch'

/** The name of a question that is asked with the target after it. */
const WITH_TARGET: Readonly<Record<string, string>> = {
  ChooseCards: 'Choose a card and a target',
  ChooseMode: 'Choose a mode or its target',
  ChooseOption: 'Choose a way or its target',
}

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
      className={cn('text-sm font-medium wrap-anywhere', className)}
    >
      {typeof words === 'string' ? <SymbolText text={words} /> : words}
    </p>
  )
}
/**
 * Follows whether `ref`'s text is cut by its clamp, as the band and the words change. Words that were cut once are
 * `long` until other words come: a phone's bar draws them smaller on one line more (`promptBand.css`). `lines` is how many lines they take.
 */
function useClamped(
  ref: RefObject<HTMLElement | null>,
  open: boolean,
): {
  clamped: boolean
  long: boolean
  lines: number
} {
  const [clamped, setClamped] = useState(false)
  const [longWords, setLongWords] = useState<string | null>(null)
  const [lines, setLines] = useState(1)
  useLayoutEffect(() => {
    const box = ref.current
    if (box === null || open) return undefined
    const check = (): void => {
      const cut = isClamped(box)
      setClamped(cut)
      setLines(Math.max(1, Math.round(box.clientHeight / parseFloat(getComputedStyle(box).lineHeight)) || 1))
      setLongWords((was) => (cut || was === box.textContent ? box.textContent : null))
    }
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
  return { clamped, long: longWords !== null, lines }
}

/**
 * The sentence of the band: one line (three beside choices, `promptBand.css`), cut with an ellipsis where it does not
 * fit, and a button that opens it whole. The live region holds every word, so a screen reader hears the whole sentence.
 */
export function PromptSentence({
  text,
  quiet = false,
  capital = false,
  coach = false,
  aside = null,
  className,
}: {
  text: ReactNode
  quiet?: boolean
  /** What stands on the rest of the sentence's line (a phone's bar quotes the asked clause there). */
  aside?: ReactNode
  /** The words start after a name that is not drawn: the first letter in view is drawn as a capital. */
  capital?: boolean
  /** The question of a decision in its home: the coach's `ask.question` anchor. */
  coach?: boolean
  className?: string
}) {
  const [open, setOpen] = useState(false)
  const words = useRef<HTMLParagraphElement>(null)
  const { clamped, long, lines } = useClamped(words, open)
  const id = useId()
  return (
    <div
      data-slot="prompt-sentence"
      data-long={long || undefined}
      data-lines={lines}
      data-open={open || undefined}
      data-quiet={quiet || undefined}
      className={cn('relative flex min-w-0 items-start gap-1', quiet && 'sr-only', className)}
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
          className={cn(
            '-my-1 shrink-0 rounded-sm p-1 text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring',
            // Under a finger the whole sentence opens it; a quote beside it takes its own presses.
            aside === null && 'pointer-coarse:before:absolute pointer-coarse:before:inset-0',
          )}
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
 * name stays for a screen reader, and the sentence draws its first letter as a capital (`Sentence`'s `lead`). Its
 * symbols in braces are drawn ("Pay {1}?").
 */
function withoutAsker(text: ReactNode, name: string): ReactNode {
  const lead = `${name}: `
  if (typeof text === 'string') {
    if (name === '' || !text.startsWith(lead)) return <SymbolText text={text} />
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
   * What the player chooses among (cards, modes, a list): under the question in the Stack panel, in a window over the
   * table where the dock or a phone's bar is the home (`home.ts`, `detailPlace`).
   */
  choices?: ReactNode
  /**
   * A rule for later that may be set with the answer ("Always Yes"): under the answers in the Stack panel and the dock,
   * in the stack sheet on a phone, whose bar has no line for it.
   */
  standing?: ReactNode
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
  /** The choices are cards that open their own window where the home has no room for them (`CardChoices`). */
  folded?: boolean
  /** The table takes presses beside the choices (a target in place of a mode): their window leaves it lit and open. */
  through?: boolean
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
 * The window a list stands in where its home has no room for it (the dock, a phone's bar): anchored over the dock, a
 * bottom sheet on a phone. Beside the dock its foot repeats the question (the answers stay in the home, one set), and
 * View table (V) shows the table through it and the window again.
 */
function DecisionWindow({
  children,
  text,
  name,
  home,
  through,
}: {
  children: ReactNode
  text: ReactNode
  name: string
  home: Home
  /** The table around the window takes presses too. */
  through: boolean
}) {
  const { id } = usePrompt()
  const [peek, setPeek] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  // In a low window the dock's body grows over the foot of the boards: the window stands on it or beside it, never under it.
  const stand = useDockStand(box, home !== 'bar')
  const beside = stand.right > 0
  useRootMark(CHOICE_OVER, !peek && !through)
  usePromptKeys({ v: () => setPeek((was) => !was) })
  // Escape hides the window before it cancels: after a preview and a search, before the prompt's Cancel (`undo.ts`).
  useEffect(() => {
    if (peek) return undefined
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.repeat || event.defaultPrevented || isTyping(event.target)) return
      event.preventDefault()
      setPeek(true)
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [peek])
  return (
    <div
      ref={box}
      data-slot="decision-window"
      style={
        stand.bottom > 0
          ? { marginBottom: stand.bottom, maxHeight: `calc(100% - ${stand.bottom}px)` }
          : beside
            ? { marginRight: stand.right, width: `min(36rem, calc(100% - ${stand.right}px))` }
            : undefined
      }
      data-beside={beside || undefined}
      data-decision={name}
      data-decision-id={id}
      data-home={home}
      data-peek={peek || undefined}
      data-through={through || undefined}
      className={cn(
        'plaque flex max-h-full gap-2 overflow-hidden rounded-xl border-2 border-brass p-3 shadow-e3',
        // Beside the dock height is what is short: View table stands at the side of the choices.
        beside ? 'flex-row' : 'flex-col',
        home === 'bar' ? 'w-full self-end rounded-b-none' : 'ms-auto w-[min(36rem,100%)] self-end',
      )}
    >
      <div
        data-slot="prompt-choices"
        className={cn(
          'fade-scroll grid min-h-0 content-start gap-2 overflow-y-auto',
          beside && 'min-w-0 flex-1',
          peek && 'invisible',
        )}
      >
        {children}
      </div>
      <div
        className={cn('flex flex-wrap items-center gap-x-2 gap-y-1', beside && 'max-w-32 shrink-0 self-end')}
      >
        <AskedQuote where="window" />
        {/* A phone's bar says the question right under the window; beside a dock the window says it too, unless it is so
            low (a phone on its side) that those lines would take the room of the choices. */}
        {home === 'bar' || beside ? null : (
          <p data-slot="window-question" aria-hidden="true" className="min-w-0 flex-1 text-sm font-semibold">
            {text}
          </p>
        )}
        <Button
          variant="ghost"
          size="sm"
          data-slot="view-table"
          // With the window away the way back lies over cards and pods: a surface of its own keeps it readable.
          className={cn('ms-auto', peek && 'border-brass bg-card shadow-e3 hover:bg-accent')}
          aria-pressed={peek}
          aria-keyshortcuts="V"
          onClick={() => setPeek((was) => !was)}
        >
          {peek ? 'Show the window' : 'View table'}
          <KeyHint>V</KeyHint>
        </Button>
      </div>
    </div>
  )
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

/** Draws `part` into `slot`, or where it is called while there is none. */
const upper = (part: ReactNode, slot: HTMLElement | null): ReactNode =>
  slot === null ? part : createPortal(part, slot)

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
      className={cn(
        'relative inline-flex hit-area h-8 items-center gap-1 rounded-md border px-2 text-xs font-medium text-muted-foreground outline-primary focus-visible:outline-2 pointer-coarse:h-11',
        // An empty stack gives its place to the passing line and to a notice, which would push it to a second line.
        count === 0 &&
          'in-[[data-slot=dock-upper]:has([data-slot=yield-slot]:not(:empty),[data-slot=take-back-slot]_[role=status])]:hidden',
      )}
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
 * the Stack panel under the asking card, the controls dock, a phone's bar), which keeps the prompt's state wherever it
 * stands; outside a table (a test of one prompt) they stand where they are called.
 */
export function PromptLayout({
  text,
  children,
  choices,
  standing,
  inline = false,
  compact = false,
  meter,
  quiet = false,
  lead,
  doing,
  folded = false,
  through = false,
  here = false,
}: PromptLayoutProps) {
  const { id, name, decision } = usePrompt()
  const { session } = useGame()
  const { home: found, element, card } = useDecisionHome()
  const slots = useContext(HomeSlotsContext)
  const home = here ? null : found
  const side = useContext(SideContext)
  const at = choicesAt(name, home, inline, folded)
  useHomeKeys(home !== null || here, askedByCard(name))
  const windowHost = useWindowHost(at === 'window' && hasContent(choices))
  // A card choice picked on the table hides its overlay; Show choices then stands with the answers (`pickOnBoard.ts`).
  const pick = usePickOnBoardHost()
  const asker = useAsker()
  const { asking: about } = usePrompt()
  const then = about?.as_one?.then
  const aims = then !== undefined && ('Target' in then || 'Choices' in then)
  const stepped = (about?.steps ?? []).length > 0
  // Over a phone's note on the stack priority's sentence stands beside the Stops button, as the reason of a pass does.
  const words = useStackWords()
  const leadSlot =
    home === 'bar' &&
    name === 'Priority' &&
    (words.lead !== '' ||
      words.says !== '' ||
      words.next !== '' ||
      words.cost !== '' ||
      words.recap.length > 0)
      ? (slots?.barLead ?? null)
      : null
  const named = detailKind(name) && asker !== null && asker.shown !== ''
  // The chip leads the dock and the bar; in the panel the asking card stands above. Either way it names the asker.
  // A payment keeps its chip in the panel too: it says what is being done ("Casting", "Plainscycling").
  const chip = (home !== 'panel' || name === 'PayMana') && named
  const title = (
    <p data-slot="prompt-title" className="sr-only">
      Your decision:{' '}
      {(aims ? WITH_TARGET[name] : undefined) ??
        (Object.hasOwn(DECISION_LABEL, name) ? DECISION_LABEL[name as DecisionName] : name)}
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
        {pick.value.hidden ? <PickOnBoardButton pick={pick.value} /> : null}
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
        {/* A phone's bar has two lines for it, as for every question: longer words are cut and open at a press. */}
        {home === 'bar' ? (
          <PromptSentence coach text={text} className="flex-1 basis-44" />
        ) : (
          // Two lines at all times in the dock, so a shorter or a longer sentence of the same question moves nothing.
          <LiveText
            coach={home !== null}
            className={cn('min-w-0 flex-1 basis-44', home === 'dock' && 'min-h-10 content-center')}
          >
            {text}
          </LiveText>
        )}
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
      <StepChips asked={typeof text === 'string' ? text : undefined}>{meterBySteps ? meter : null}</StepChips>
      {upper(
        <PromptSentence
          text={named && home !== null ? withoutAsker(text, asker.shown) : withoutAsker(text, '')}
          quiet={quiet && side !== null}
          capital={named && home !== null}
          coach={home !== null}
          // A phone's bar holds the quote under the question, in the room its answers leave.
          aside={
            chip && home === 'bar' && !stepped && !(at === 'window' && hasContent(choices)) ? (
              <AskedQuote where="bar" question={seenWords(text)} />
            ) : null
          }
        />,
        leadSlot,
      )}
      {/* The dock draws no card: the asked clause is quoted, in the list's window when one stands over it. */}
      {chip && home === 'dock' && !(at === 'window' && hasContent(choices)) ? (
        <AskedQuote where="line" question={seenWords(text)} />
      ) : null}
      {hasContent(meter) && !meterBySteps ? (
        <div data-slot="prompt-meter" className="flex min-w-0 flex-wrap items-center gap-2 empty:hidden">
          {meter}
        </div>
      ) : null}
      <SameAnswer />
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
            <DecisionWindow text={text} name={name} home={home ?? 'dock'} through={through}>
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
          {home !== 'bar'
            ? standing
            : hasContent(standing) && side !== null && side.detail !== null
              ? createPortal(
                  <div data-slot="prompt-standing" className="min-w-0">
                    {standing}
                  </div>,
                  side.detail,
                )
              : null}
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
            {/* The panel says it to a screen reader; the eye is at the buttons. */}
            {named ? (
              <p
                aria-hidden="true"
                data-slot="dock-asks"
                className="truncate text-right text-sm font-semibold"
              >
                Pay for {asker.shown}
              </p>
            ) : null}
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
  return element === null ? null : createPortal(line, element)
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
