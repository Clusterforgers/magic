/**
 * The keys of a decision in its home (`docs/ui-design.md`, Keys): A moves the focus to the answer, Enter with nothing
 * focused presses the primary answer, Space on a card already chosen does too, and during a board choice Tab runs from the answers through the detail to the lit
 * objects of the table (opponents, your board, the hand) and back, skipping what cannot be chosen.
 */
import { useEffect } from 'react'
import { isFocusFree } from './usePrimaryKey'
import { usePromptKeys } from './usePromptKeys'

/** What can be pressed. */
const ENABLED = ':not(:disabled):not([aria-disabled="true"])'

/** What a Tab can land on. */
const FOCUSABLE =
  ':is(button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex="0"]):not([aria-disabled="true"])'

/** The controls that choose something in a question: its modes, its costs, its players, its cards. */
const CHOICES = `:is(:is([data-slot="prompt-choices"], [data-slot="player-answers"]) ${FOCUSABLE}, [data-slot="choice-overlay"] button:is([data-object-id], [data-candidate])${ENABLED})`

/**
 * The parts of the page that hold the decision on show, in reading order: the window its choices stand in where its home
 * has no room for them, its home (the opening hand's panel has none), and the dock where a payment is answered
 * (`answersInDock`).
 */
const parts = (): HTMLElement[] => {
  const window = document.querySelector<HTMLElement>(
    '[data-slot="decision-window"], [data-slot="choice-overlay"]:not([data-opening], [hidden])',
  )
  const home = document.querySelector<HTMLElement>('[data-coach="ask"], [data-opening]')
  const dock = document.querySelector<HTMLElement>('[data-slot="dock-answers"]')
  return [window, home, dock].filter((part) => part !== null)
}

const within = (selector: string): HTMLElement[] =>
  parts().flatMap((part) => [...part.querySelectorAll<HTMLElement>(selector)])

/** The first control of the decision, in its home or the dock, that matches `selector`. */
export const homeControl = (selector: string): HTMLElement | undefined => within(selector)[0]

/** The filled button, or a plain Yes or No, which fill neither. */
const isMain = (button: HTMLElement): boolean =>
  button.dataset['variant'] === 'default' || button.dataset['answer'] !== undefined
const goesBack = (button: HTMLElement): boolean => button.dataset['slot'] === 'undo'

/** The home's answers that can be pressed, the primary (the filled button) first. */
export function answerButtons(): HTMLElement[] {
  const buttons = within('[data-slot="prompt-actions"] > button:not(:disabled):not([aria-disabled="true"])')
  return [...buttons.filter(isMain), ...buttons.filter((button) => !isMain(button))]
}

/**
 * Where A may land, best first: the primary answer, the choices of the question, what the question lights on the table,
 * the other answers, and what backs out last.
 */
export function answerStops(): HTMLElement[] {
  const buttons = answerButtons()
  return [
    ...buttons.filter(isMain),
    ...within(CHOICES),
    ...(boardChoice() ? litObjects() : []),
    ...buttons.filter((button) => !isMain(button) && !goesBack(button)),
    ...buttons.filter(goesBack),
  ]
}

/** How many frames A waits for an answer to come where only a way back is there: the choices of a question load apart. */
const MOST_FRAMES = 120

/**
 * Moves the focus to the first answer that takes it, as the A key does; false when there is none. While a Confirm waits
 * for the press before it to be over (`carryOver.ts`), or the choices still load and only a way back is there, it waits
 * for them: no land that pays and no Cancel is taken in their place.
 */
export function focusAnswers(): boolean {
  const from = document.activeElement
  const asked = shownDecision()
  const land = (frames: number): boolean => {
    const stops = answerStops()
    const early = within('[data-waiting]').length > 0 || stops.every(goesBack)
    if (early && frames > 0) {
      requestAnimationFrame(() => {
        // Another question, or a focus moved meanwhile, takes the key's place.
        if (shownDecision() === asked && document.activeElement === from) land(frames - 1)
      })
      return stops.length > 0
    }
    return stops.some((stop) => {
      stop.focus()
      return document.activeElement === stop
    })
  }
  return land(MOST_FRAMES)
}

/** The id of the decision on show; undefined for none. */
const shownDecision = (): string | undefined =>
  document.querySelector<HTMLElement>('[data-decision-id]')?.dataset['decisionId']

/** The objects a board choice lights, in reading order: the opponents, your board, then the hand. */
export function litObjects(): HTMLElement[] {
  return ['opponents', 'own', 'hand'].flatMap((area) => [
    ...document.querySelectorAll<HTMLElement>(
      `[data-area="${area}"] button[data-object-id]:is([data-highlight="legal"], [data-highlight="selected"])`,
    ),
  ])
}

/** The ring a Tab follows during a board choice: the home in the page's order, then the lit objects. */
export function tabRing(): HTMLElement[] {
  return [...within(FOCUSABLE), ...litObjects()]
}

/** The element after (or before, `back`) `current` in `ring`, round to the start; null when `current` is not in it. */
export function nextInRing<T>(ring: readonly T[], current: T, back: boolean): T | null {
  const at = ring.indexOf(current)
  if (at < 0 || ring.length === 0) return null
  return ring[(at + (back ? ring.length - 1 : 1)) % ring.length] ?? null
}

/** Whether the table waits for a press on it (`isBoardChoice`). */
export const boardChoice = (): boolean => document.querySelector('[data-board-choice]') !== null

/**
 * Whether a Space at `target` answers: it stands on a card the question already chose. Enter still lets the card go.
 */
export function spaceAnswers(target: EventTarget | null): target is HTMLElement {
  return (
    target instanceof HTMLElement &&
    boardChoice() &&
    target.matches('button[data-object-id][data-highlight="selected"]')
  )
}

/** The keys of the decision in its home while `enabled`; `enter`: Enter presses the primary answer (a card's question; the game's have keys of their own). */
export function useHomeKeys(enabled: boolean, enter: boolean): void {
  usePromptKeys({ a: () => void focusAnswers() }, enabled)
  useEffect(() => {
    if (!enabled) return undefined
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return
      if (event.key === 'Enter' && enter && !event.repeat && isFocusFree(event.target)) {
        const [primary] = answerButtons()
        // A final Confirm that waits for the press before it to be over (`carryOver.ts`): no other answer takes its key.
        if (primary === undefined || within('[data-waiting]').length > 0) return
        event.preventDefault()
        primary.click()
        return
      }
      if (event.key === ' ' && !event.repeat && !event.shiftKey && spaceAnswers(event.target)) {
        const primary = answerButtons().find(isMain)
        if (primary === undefined || within('[data-waiting]').length > 0) return
        event.preventDefault()
        // The key comes up on whatever has the focus: a card that kept it would take that for a press.
        event.target.blur()
        primary.click()
        return
      }
      if (event.key !== 'Tab' || !boardChoice() || !(document.activeElement instanceof HTMLElement)) return
      const ring = tabRing()
      const from = document.activeElement
      if (!ring.includes(from)) return
      // Inside the home the page's own order holds (detail, then answers); the ring takes over only at its edges and
      // among the lit objects, so the keyboard crosses from the home to them and back and skips what is not lit.
      const own = ring.filter((element) => parts().some((part) => part.contains(element)))
      const edge = event.shiftKey ? own[0] : own.at(-1)
      if (own.includes(from) && from !== edge) return
      event.preventDefault()
      // The next element that takes the focus: one in a hidden part of the home does not.
      let at: HTMLElement | null = from
      for (let step = 0; step < ring.length; step += 1) {
        at = at === null ? null : nextInRing(ring, at, event.shiftKey)
        if (at === null || at === from) return
        at.focus()
        if (document.activeElement === at) return
      }
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [enabled, enter])
}
