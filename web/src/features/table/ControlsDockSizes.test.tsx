// Goal: at every window width the controls dock holds at most five controls: one Stops button, which opens every pace setting (the stops' side and Keep, Full Control, "Auto-skip triggers", "Pass until my turn", the stack stops) and marks the ones not at rest, then the pass controls, the primary pass button last and 44 px high in the corner, its words naming what passing does for the prompt on screen (whole, with key hints, from a 1150 px main area; short without them below it), every control reachable by Tab in the order of reading, and Space, Enter and Control meaning what they always meant.
import { act, screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { Answer, FullControlMode, Step, YieldUntil } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { primaryButton } from '@/test-utils/passControls'
import { renderTable } from '@/test-utils/tableHarness'

const DESK = ['stops-button', 'secondary-action', 'more-passing', 'primary-action']
// A phone's bar adds the Stack chip that opens the stack sheet.
const PHONE = ['bar-stack', 'stops-button', 'more-passing', 'primary-action']

/** Window widths with the controls each shows, in the order of reading. */
const SIZES: ReadonlyArray<[number, number, string[]]> = [
  [1920, 1080, DESK],
  [1600, 1000, DESK],
  [1440, 900, DESK],
  [1280, 720, DESK],
  [1024, 768, DESK],
  [390, 844, PHONE],
]

interface Situation {
  width?: number
  height?: number
  /** Whether it is the viewer's turn (seat 0). */
  own?: boolean
  step?: Step
  /** The top spell of the fixture on the stack (`true`), all three of its spells (`'many'`) or none. */
  stacked?: boolean | 'many'
  /** Whether a Priority decision is on screen; the stops are there without one. */
  prompt?: boolean
  fullControl?: FullControlMode
}

/** A table whose viewer faces priority, or nothing, in a window, with spies for what the session is asked. */
function dockOf({
  width = 1600,
  height = 720,
  own = false,
  step = 'DeclareBlockers',
  stacked = true,
  prompt = true,
  fullControl = 'Off',
}: Situation = {}) {
  const answer = vi.fn((_answer: Answer) => true)
  const yieldUntil = vi.fn((_until: YieldUntil) => true)
  const setFullControl = vi.fn((_mode: FullControlMode) => true)
  const table = renderTable({
    options: { viewport: { width, height } },
    session: { answer, yieldUntil, setFullControl },
    state: (state) => {
      const view = clone(must(state.view))
      view.turn = { ...view.turn, step, active: own ? 0 : 1 }
      if (!stacked) view.stack = { count: 0, cards: [] }
      else if (stacked !== 'many') view.stack = { count: 1, cards: (view.stack.cards ?? []).slice(-1) }
      return {
        ...state,
        view,
        fullControl,
        status: 'open',
        pending: prompt
          ? {
              id: 4,
              decision: {
                player: 0,
                kind: {
                  Priority: {
                    playable_lands: [],
                    castable: [],
                    mana_abilities: [],
                    can_act: false,
                    can_pass: true,
                  },
                },
              },
            }
          : null,
      }
    },
  })
  return { ...table, answer, yieldUntil, setFullControl }
}

const AUTO = { order_triggers: false, assign_damage: false, smart_stops: false }

const dock = (): HTMLElement => must(document.querySelector<HTMLElement>('[data-region="controls"]'))
const slotOf = (element: HTMLElement): string => element.dataset['slot'] ?? ''
const visible = (element: HTMLElement): boolean => element.closest('[hidden], [aria-hidden="true"]') === null

/** The outermost group (a ladder, Full Control) around `button` inside the dock, or the button itself. */
function controlOf(button: HTMLElement): HTMLElement {
  let found = button
  for (let at = button.parentElement; at !== null && at !== dock(); at = at.parentElement) {
    if (at.getAttribute('role') === 'group') found = at
  }
  return found
}

/** The controls of the dock as a person counts them: each button, and each group of buttons that works as one, once. */
function controls(): HTMLElement[] {
  const found: HTMLElement[] = []
  for (const button of dock().querySelectorAll<HTMLElement>('button')) {
    const control = controlOf(button)
    if (visible(button) && !found.includes(control)) found.push(control)
  }
  return found
}

describe.each(SIZES)('the dock at %i x %i', (width, height, expected) => {
  it('holds these controls, in the order of reading, and never more than five', () => {
    dockOf({ width, height })
    const found = controls()
    expect(found.map(slotOf)).toEqual(expected)
    expect(found.length).toBeLessThanOrEqual(5)
  })

  it('ends with the primary button, the one in the corner, 44 px high or more', () => {
    dockOf({ width, height })
    const last = must(controls().at(-1))
    expect(last).toBe(primaryButton())
    expect(last).toHaveClass('h-11')
    expect(dock()).toContainElement(last)
  })

  it('has the pace settings once in the page, behind the Stops button', async () => {
    const { user } = dockOf({ width, height })
    expect(dock().querySelectorAll('[data-slot="stops-button"]')).toHaveLength(1)
    expect(document.querySelector('[data-slot="stop-ladder"]'), 'drawn while shut').toBeNull()
    await user.click(must(dock().querySelector<HTMLElement>('[data-slot="stops-button"]')))
    for (const slot of ['stop-ladder', 'full-control', 'auto-skip', 'pass-turn', 'stack-stops']) {
      expect(document.querySelectorAll(`[data-slot="${slot}"]`), slot).toHaveLength(1)
      expect(dock().querySelector(`[data-slot="${slot}"]`), slot).toBeNull()
    }
  })

  it('over a stack of three draws "Resolve all" beside the primary button in place of "End turn", within five controls', async () => {
    const { user, yieldUntil } = dockOf({ width, height, stacked: 'many' })
    const found = controls().map(slotOf)
    expect(found.length).toBeLessThanOrEqual(5)
    expect(found.at(-1)).toBe('primary-action')
    expect(found).not.toContain('secondary-action')
    const phone = width <= 640
    // A phone's bar has no room for it: its menu holds it, as it holds "End turn".
    expect(found.at(-2)).toBe(phone ? 'more-passing' : 'resolve-all')
    expect(found.filter((slot) => slot !== 'resolve-all')).toEqual(
      expected.filter((slot) => slot !== 'secondary-action'),
    )
    if (!phone) {
      await user.click(must(dock().querySelector<HTMLElement>('[data-slot="resolve-all"]')))
      expect(yieldUntil.mock.calls).toEqual([['Resolve']])
    }
  })
})

describe('the Stops button', () => {
  it.each([1600, 1024])('at %i px opens the stops, Full Control and the auto-passes', async (width) => {
    const { user } = dockOf({ width, height: 768 })
    const button = screen.getByRole('button', { name: 'Stops, none set' })
    expect(button).toHaveAttribute('aria-haspopup', 'dialog')
    expect(button).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('dialog', { name: 'Stops and Full Control' })).toBeNull()
    await user.click(button)
    const panel = screen.getByRole('dialog', { name: 'Stops and Full Control' })
    expect(button).toHaveAttribute('aria-expanded', 'true')
    const names = [...panel.querySelectorAll<HTMLElement>('button, [role="switch"]')].map(
      (control) => control.getAttribute('aria-label') ?? control.textContent ?? '',
    )
    expect(names).toEqual([
      'Mine, none set',
      'Theirs, none set',
      'Keep stops',
      'Full Control: off',
      'Full Control options',
      'Auto-skip triggers',
      'Auto-skip list, empty',
      'Pass until my turn',
      'Stack stops: every spell and ability',
    ])
  })

  it.each([
    ['nothing', {}, 'Stops, none set', []],
    [
      'passing until the own turn',
      { yielding: 'MyTurnThrough' as const },
      'Stops, none set, passing until my turn',
      ['passTurn'],
    ],
    [
      'auto-skipped triggers and fewer stack stops',
      { autoChoices: { ...AUTO, skip_triggers: true, stack_stops: 'Aimed' as const } },
      'Stops, none set, auto-skipping triggers, fewer stack stops',
      ['skipTriggers', 'stackStops'],
    ],
    [
      'Full Control alone, which sets the auto-passes aside',
      { fullControl: 'Held' as const, autoChoices: { ...AUTO, skip_triggers: true } },
      'Stops, none set, Full Control held',
      ['fullControl'],
    ],
  ])('marks %s on the button without opening it', (_what, held, name, marks) => {
    const { update } = dockOf({ width: 1280, height: 720 })
    update(() => held)
    const button = screen.getByRole('button', { name })
    expect(
      [...button.querySelectorAll<HTMLElement>('[data-slot="pace-mark"]')].map(
        (mark) => mark.dataset['mark'],
      ),
    ).toEqual(marks)
  })

  it('counts the stops and says when Full Control is on', () => {
    const { update } = dockOf({ width: 1024, height: 768 })
    update(() => ({
      stops: [
        { side: 'Own', step: 'Main1', keep: false },
        { side: 'Opponent', step: 'End', keep: true },
      ],
      fullControl: 'Held',
    }))
    expect(screen.getByRole('button', { name: 'Stops, 2 set, Full Control held' })).toHaveTextContent(
      '2 stops',
    )
  })
})

describe('the pass button', () => {
  it.each([
    ['a spell on the stack', { stacked: true }, 'Resolve Lightning Bolt', 'Resolve', true],
    [
      'your first main phase',
      { own: true, stacked: false, step: 'Main1' as const },
      'Next: Combat',
      'Next: Combat',
      true,
    ],
    [
      'your declare attackers',
      { own: true, stacked: false, step: 'DeclareAttackers' as const },
      'Next: Declare blockers',
      'Next: Blocks',
      true,
    ],
    ['an opponent’s empty step', { stacked: false, step: 'Upkeep' as const }, 'Continue', 'Continue', true],
  ])('says what passing does in %s, at every size', (_name, situation, whole, short, endTurn) => {
    const own = 'own' in situation && situation.own
    for (const [width, height, words] of [
      [1920, 1080, whole],
      [1024, 768, short],
      [390, 844, short],
    ] as const) {
      const { unmount } = dockOf({ ...situation, width, height })
      expect(primaryButton()).toHaveTextContent(words)
      // "End turn" beside the button; on another player's turn a phone keeps what stands there in the menu.
      const beside = endTurn && (width > 640 || own === true)
      expect(dock().querySelector('[data-slot="secondary-action"]') !== null).toBe(beside)
      unmount()
    }
  })

  it('draws only "End turn" in the end step of your turn, at every size, so no Resolve turns into it', () => {
    for (const [width, height] of [
      [1920, 1080],
      [1024, 768],
      [390, 844],
    ] as const) {
      const { unmount } = dockOf({ own: true, stacked: false, step: 'End', width, height })
      expect(dock().querySelector('[data-slot="primary-action"]')).toBeNull()
      expect(must(dock().querySelector('[data-slot="secondary-action"]'))).toHaveAccessibleName('End turn')
      unmount()
    }
  })

  it.each([
    [1920, 1080, true],
    [1600, 1000, true],
    [1440, 900, true],
    [1433, 900, true],
    [1432, 900, false],
    [1280, 720, false],
    [1024, 768, false],
    [390, 844, false],
  ])('draws the key hints at %i x %i: %s', (width, height, hints) => {
    dockOf({ own: true, stacked: false, step: 'Main1', width, height })
    expect(dock().querySelectorAll('[data-slot="key-cap"]').length > 0).toBe(hints)
    // The keys are still told: by a tooltip and to a screen reader, whatever the window.
    expect(primaryButton()).toHaveAttribute('aria-keyshortcuts', 'Space')
    expect(primaryButton()).toHaveAttribute('title', 'Space')
    // A touch screen has no keys: the caps it would draw are left out there.
    for (const cap of dock().querySelectorAll('[data-slot="key-cap"]'))
      expect(cap).toHaveClass('pointer-coarse:hidden')
  })

  it('leaves the spell’s name to the stack strip in a dock without hints, and says it to a screen reader', () => {
    dockOf({ width: 1280, height: 720 })
    expect(primaryButton()).toHaveTextContent(/^Resolve$/)
    expect(primaryButton()).toHaveAccessibleDescription(/Lightning Bolt resolves/)
  })

  it('is described as passing priority, though it never says so in words', () => {
    dockOf({ own: true, stacked: false, step: 'Main1' })
    expect(primaryButton()).toHaveAccessibleDescription('Passes priority.')
    expect(primaryButton()).not.toHaveTextContent(/pass priority/i)
  })

  it('is not there without a Priority decision, which leaves the Stops button alone in the dock', () => {
    dockOf({ prompt: false })
    expect(controls().map(slotOf)).toEqual(['stops-button'])
    expect(document.querySelector('[data-slot="primary-action"]')).toBeNull()
  })

  it('leaves the Stops button alone in the dock of a phone without a decision', () => {
    dockOf({ prompt: false, width: 390, height: 844 })
    expect(controls().map(slotOf)).toEqual(['stops-button'])
  })

  it('ends the turn in one press on a phone too, and passes another player’s from the menu', async () => {
    const mine = dockOf({ width: 390, height: 844, own: true, stacked: false, step: 'Main1' })
    await mine.user.click(within(dock()).getByRole('button', { name: 'End turn' }))
    expect(mine.yieldUntil).toHaveBeenCalledExactlyOnceWith('EndOfTurn')
    mine.unmount()
    const theirs = dockOf({ width: 390, height: 844, stacked: false, step: 'Upkeep' })
    expect(dock().querySelector('[data-slot="secondary-action"]')).toBeNull()
    await theirs.user.click(screen.getByRole('button', { name: 'More ways to pass' }))
    const items = (await screen.findAllByRole('menuitem')).map((item) => item.textContent)
    expect(items).toEqual(['Pass turn', 'Pass until my turn'])
    await theirs.user.click(await screen.findByRole('menuitem', { name: 'Pass turn' }))
    expect(theirs.yieldUntil).toHaveBeenCalledExactlyOnceWith('EndOfTurn')
  })
})

describe('the keyboard', () => {
  /** The controls Tab visits from `start` until focus leaves the dock, named by slot or label. */
  async function walk(user: ReturnType<typeof dockOf>['user'], start: HTMLElement): Promise<string[]> {
    act(() => start.focus())
    const seen = [label(start)]
    for (let step = 0; step < 30; step += 1) {
      await user.tab()
      const at = document.activeElement
      if (!(at instanceof HTMLElement) || !dock().contains(at)) break
      seen.push(label(at))
    }
    return seen
  }
  const label = (element: HTMLElement): string =>
    element.dataset['slot'] === 'button' || element.dataset['slot'] === 'stop'
      ? (element.getAttribute('aria-label') ?? '')
      : (element.dataset['slot'] ?? '')

  it.each([1600, 1024])(
    'at %i px reaches the Stops button, then the pass controls, and the panel from the button alone',
    async (width) => {
      const { user } = dockOf({ width, height: 768, own: true, stacked: false, step: 'Main1' })
      const stops = screen.getByRole('button', { name: /^Stops/ })
      expect(await walk(user, stops)).toEqual([
        'stops-button',
        'secondary-action',
        'more-passing',
        'primary-action',
      ])

      act(() => stops.focus())
      await user.keyboard('{Enter}')
      const panel = screen.getByRole('dialog', { name: 'Stops and Full Control' })
      await waitFor(() => expect(panel).toContainElement(document.activeElement as HTMLElement))
      // Tab reaches every setting of the panel in the order of reading.
      const seen = [label(document.activeElement as HTMLElement)]
      for (let step = 0; step < 8; step += 1) {
        await user.tab()
        seen.push(label(document.activeElement as HTMLElement))
      }
      expect(seen).toEqual([
        'Mine, none set',
        'Theirs, none set',
        'keep-stops',
        'full-control-toggle',
        'full-control-menu',
        'auto-skip-switch',
        'auto-skip-list-button',
        'pass-turn-switch',
        'stack-stops',
      ])
      await user.keyboard('{Escape}')
      await waitFor(() => expect(stops).toHaveFocus())
      expect(screen.queryByRole('dialog', { name: 'Stops and Full Control' })).toBeNull()
    },
  )

  it.each([
    [1600, 1000],
    [390, 844],
  ])('keeps Space, Enter and Control as they were at %i px, with focus on nothing', async (width, height) => {
    const { user, answer, yieldUntil, setFullControl } = dockOf({
      width,
      height,
      own: true,
      stacked: false,
      step: 'Main1',
    })
    act(() => (document.activeElement as HTMLElement | null)?.blur())
    await user.keyboard(' ')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ Priority: 'Pass' })
    await user.keyboard('{Enter}')
    expect(yieldUntil).toHaveBeenCalledExactlyOnceWith('EndOfTurn')
    await user.keyboard('{Control}')
    expect(setFullControl).toHaveBeenCalledExactlyOnceWith('NextWindow')
  })

  it('leaves the keys to a stop that has focus, as to any button', async () => {
    const { user, answer } = dockOf({ width: 1600, own: true, stacked: false, step: 'Main1' })
    act(() => must(screen.getAllByRole('button', { name: /stop: / })[0]).focus())
    await user.keyboard(' ')
    expect(answer).not.toHaveBeenCalled()
  })
})
