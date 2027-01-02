// Goal: the shared strip between the boards is one status line of fixed height in every prompt and between prompts: the stack chips, the line that says what the game waits for, who has priority and the ticker; it holds no question, clock or answer, which stand in the decision's home; on a phone the strip is a lower line, drawn as a line in the phase's colour while it has nothing to show.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { act, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { PlayState } from '@/play/store'
import type { ObjectView } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import type { Viewport } from './layout'
import { SAID_AFTER_MS } from './SharedStrip'

const strip = (): HTMLElement => screen.getByRole('region', { name: 'Turn and priority' })
const sheet = (): HTMLElement => must(strip().querySelector<HTMLElement>('[data-slot="shared-sheet"]'))

describe('the strip', () => {
  it('is a cell of the grid between the boards, filled by one line that never grows', () => {
    renderTable({ seats: 2 })
    expect(strip()).toHaveAttribute('data-region', 'shared')
    expect(strip()).toHaveClass('relative', 'z-20', 'min-h-0')
    expect(sheet()).toHaveClass('absolute', 'inset-0', 'overflow-hidden', 'plaque')
  })

  it.each<[string, Viewport]>([
    ['1920x1080', { width: 1920, height: 1080 }],
    ['1366x768', { width: 1366, height: 768 }],
    ['1024x768', { width: 1024, height: 768 }],
    ['390x844', { width: 390, height: 844 }],
  ])('holds no part of a decision at %s: its home does', (_name, viewport) => {
    const table = renderTable({ seats: 2, options: { viewport } })
    table.update(() => ({ pending: { id: 9, decision: { player: 0, kind: { YesNo: { source: 1 } } } } }))
    for (const slot of ['prompt-text', 'prompt-actions', 'response-clock', 'prompt-choices']) {
      expect(strip().querySelector(`[data-slot="${slot}"]`), slot).toBeNull()
    }
    expect(document.querySelectorAll('[data-slot="decision-line"]')).toHaveLength(1)
  })

  it('is stacked above the lines of combat and below the hand dock and the controls', () => {
    const { container } = renderTable({ seats: 2 })
    expect(strip()).toHaveClass('z-20')
    for (const name of ['hand', 'controls']) {
      expect(must(container.querySelector(`[data-area="${name}"]`))).toHaveClass('z-30')
    }
  })
})

describe('what it says', () => {
  it('leaves out "You have priority" beside the seat`s own prompt, which its home says', () => {
    renderTable({ seats: 4 })
    expect(strip()).not.toHaveTextContent('has priority')
    expect(strip().querySelector('[data-decision]')).toBeNull()
    expect(document.querySelector('[data-decision="Priority"]')).not.toBeNull()
  })

  it('leaves the recap its room between an answer and the next question, when nobody is waited for', () => {
    const table = renderTable({ seats: 2 })
    const beside = (slot: string): boolean | undefined =>
      strip().querySelector(`[data-slot="${slot}"]`)?.className.includes('has([data-slot=recap])]:sr-only')
    // This seat holds priority: its answer is on its way, then the server passes for it.
    table.update(() => ({ pending: null, answered: { YesNo: false } }))
    expect(beside('waiting-line')).toBe(true)
    table.update(() => ({ answered: null }))
    expect(beside('waiting-line')).toBe(false)
  })

  it.each([
    ['a pass', 'Priority', true],
    ['an answer as a spell resolves', 'YesNo', false],
    ['an attack', 'DeclareAttackers', false],
  ] as const)('says who has priority only while the game waits for %s', (_what, kind, said) => {
    renderTable({
      seats: 4,
      state: (state) => ({
        ...state,
        pending: null,
        deciding: [{ seat: 1, kind }],
        view: { ...must(state.view), priority: { holder: 2, passed: [0] } },
      }),
    })
    expect(strip().querySelector('[data-slot="priority"]') !== null).toBe(said)
    expect(strip()).not.toHaveTextContent('Nobody has priority')
  })

  it('names on a phone who the game waits for and keeps what they decide for the title and a reader', () => {
    renderTable({
      seats: 4,
      options: { viewport: { width: 390, height: 844 } },
      state: (state) => ({ ...state, pending: null, deciding: [{ seat: 1, kind: 'DeclareAttackers' }] }),
    })
    const line = must(strip().querySelector<HTMLElement>('[data-slot="waiting-line"]'))
    expect(line).toHaveTextContent(/^Waiting for \w+ to declare attackers$/)
    expect(line).toHaveAttribute('title', line.textContent)
    const quiet = must(line.querySelector('span'))
    expect(quiet).toHaveClass('max-sm:sr-only')
    expect(quiet).toHaveTextContent('to declare attackers')
  })

  it('shows at once who the game waits for, and reads it aloud only when the wait lasts', () => {
    vi.useFakeTimers()
    try {
      const { update } = renderTable({ seats: 4 })
      const waitFor = (holder: number | null): void =>
        update((state) => ({
          pending: null,
          view: { ...must(state.view), priority: holder === null ? null : { holder, passed: [] } },
        }))
      const text = (slot: string): string =>
        must(strip().querySelector<HTMLElement>(`[data-slot="${slot}"]`)).textContent
      const live = must(strip().querySelector('[data-slot="waiting-said"]'))
      expect(live).toHaveAttribute('aria-live', 'polite')
      const heard = new Set<string>()
      expect(live).toBeEmptyDOMElement()
      for (const holder of [1, 2, 3, 1, 2, 3]) {
        waitFor(holder)
        expect(text('waiting-line')).toMatch(/^Waiting for /)
        act(() => void vi.advanceTimersByTime(SAID_AFTER_MS - 1))
        heard.add(text('waiting-said'))
      }
      expect([...heard]).toEqual([''])
      act(() => void vi.advanceTimersByTime(1))
      expect(text('waiting-said')).toBe(text('waiting-line'))
    } finally {
      vi.useRealTimers()
    }
  })

  it.each([[[]], [[1]]])(
    'says that this seat is passed for, not that it has priority (%j passed)',
    (passed) => {
      renderTable({
        seats: 4,
        state: (state) => ({
          ...state,
          pending: null,
          view: { ...must(state.view), priority: { holder: 0, passed } },
        }),
      })
      expect(strip().querySelector('[data-slot="waiting-line"]')).toHaveTextContent(
        /^Passing for you: no stop at /,
      )
      expect(strip()).not.toHaveTextContent('has priority')
    },
  )

  it.each([
    ['a phone', { width: 390, height: 844 }, true],
    ['a desktop', { width: 1400, height: 900 }, false],
  ] as const)(
    'says on %s why it passes, in the dock beside Stops where the strip has no room',
    (_name, viewport, dock) => {
      const table = renderTable({
        seats: 4,
        options: { viewport },
        state: (state) => ({
          ...state,
          pending: null,
          view: { ...must(state.view), priority: { holder: 0, passed: [] } },
        }),
      })
      const note = () => document.querySelector('[data-region="controls"] [data-slot="passing-note"]')
      expect(note() !== null).toBe(dock)
      // The live line of the strip says it to a screen reader once; the dock's is for the eye.
      if (dock) {
        expect(note()).toHaveTextContent(/^Passing for you: no stop at /)
        expect(note()).toHaveAttribute('aria-hidden', 'true')
      }
      table.update((state) => ({ view: { ...must(state.view), priority: { holder: 1, passed: [] } } }))
      // Another seat holds it: over a stack, which takes the strip's line, the dock says for whom the game waits.
      expect(note()?.textContent ?? null).toBe(
        dock ? must(document.querySelector('[data-slot="waiting-line"]')).getAttribute('title') : null,
      )
      table.update((state) => ({ view: { ...must(state.view), stack: { count: 0, cards: [] } } }))
      expect(note()).toBeNull()
    },
  )

  it.each([
    ['an ability', 'Ability', 'Whenever another creature enters, you gain 1 life.', 'you gain 1 life'],
    ['an ability without words', 'Ability', undefined, null],
    ['a spell', 'Card', 'You gain 1 life.', null],
  ] as const)('says beside the name what %s on top of the stack does', (_name, kind, rules_text, says) => {
    renderTable({
      seats: 4,
      state: (state) => {
        const top = must(must(state.view).stack.cards?.at(-1))
        const object = { ...must(state.objectsById[top]), kind, rules_text } as ObjectView
        return { ...state, objectsById: { ...state.objectsById, [top]: object } }
      },
    })
    const drawn = strip().querySelector('[data-slot="chip-says"]')
    expect(drawn?.textContent ?? null).toBe(says)
    // The name and the first word stay two words to a speech program.
    if (says !== null) expect(must(drawn?.closest('button')).textContent).toContain(` ${says}`)
  })

  it('has the stack chips', () => {
    renderTable({ seats: 4 })
    expect(strip().querySelector('[data-slot="stack-chips"]')).not.toBeNull()
  })

  it('drops the key to the combat lines on a phone', () => {
    renderTable({ seats: 2, options: { viewport: { width: 390, height: 844 } } })
    expect(strip().className).toContain('max-sm:[&_[data-slot=combat-key]]:hidden')
    expect(within(strip()).queryByText(/^Your decision/)).toBeNull()
  })

  it('starts beside the pod column, so it never covers your life, and at the edge on a phone', () => {
    const { unmount } = renderTable({ seats: 2, options: { viewport: { width: 1600, height: 1000 } } })
    // The pod column of 168 px and a gap of 8.
    expect(sheet().style.left).toBe('176px')
    unmount()
    renderTable({ seats: 2, options: { viewport: { width: 390, height: 844 } } })
    expect(sheet().style.left).toBe('')
  })
})

describe('a phone strip with nothing to show', () => {
  // The rule of the app stylesheet that draws such a strip as a line in the phase's colour instead of an empty plaque.
  const css = readFileSync(join(import.meta.dirname, '../../index.css'), 'utf8')
  const quiet = must(/(\[data-slot='shared-sheet'\]:not\([\s\S]*?\))\s*\{/.exec(css)?.[1]).replace(
    /\s+/g,
    ' ',
  )
  const emptyStack = (state: PlayState): PlayState =>
    state.view === null
      ? state
      : { ...state, view: { ...state.view, stack: { ...state.view.stack, cards: [] } } }

  it.each<[string, (state: PlayState) => PlayState, boolean]>([
    ['your own priority over an empty stack', emptyStack, true],
    ['a stack', (state) => state, false],
    ['a seat the game waits for', (state) => ({ ...emptyStack(state), pending: null }), false],
  ])('is a line at %s: %s', (_name, state, line) => {
    renderTable({ seats: 2, state, options: { viewport: { width: 390, height: 600 } } })
    expect(sheet().matches(quiet)).toBe(line)
  })
})
