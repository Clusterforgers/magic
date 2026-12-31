// Goal: the Priority prompt passes through one primary button whose words say what passing does now (resolve, the next step, continue; never "End turn"), an "End turn" button of its own beside it and a small menu, each asking the session for the right yield exactly once per prompt; in the last window of the own turn only "End turn" is drawn, so a Resolve pressed twice never ends the turn; Space or Enter presses the buttons only when nothing else has the keyboard; and nothing says "pass priority" except the description a screen reader gets.
import { act, screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { PlayState } from '@/play/store'
import type {
  StateView,
  Answer,
  FullControlMode,
  ObjectId,
  PriorityOptions,
  Step,
  YieldUntil,
} from '@/protocol/generated'
import { defaultTeams } from '@/lib/teams'
import { clone, must } from '@/test-utils/batches'
import { primaryButton } from '@/test-utils/passControls'
import { renderTable } from '@/test-utils/tableHarness'
import { GameTable } from '../GameTable'
import { buildFixture } from '../dev/fixture'

const fixture = buildFixture({ seats: 2 })
const hand = must(fixture.view.players[0]?.hand.cards)
const landInHand = must(
  hand.find((id) => fixture.view.objects.find((object) => object.id === id)?.types.includes('Land')),
)

const options = (over: Partial<PriorityOptions> = {}): PriorityOptions => ({
  playable_lands: [],
  castable: [],
  mana_abilities: [],
  can_act: false,
  can_pass: true,
  ...over,
})

interface Situation {
  /** The step the table is in; the declare-blockers step of the fixture by default. */
  step?: Step
  /** Whose turn: the viewer's (seat 0) or the opponent's. */
  own?: boolean
  /** The top spell of the fixture on the stack (`true`), all three of its spells (`'many'`) or none. */
  stacked?: boolean | 'many'
  given?: PriorityOptions
  /** What the session answers to a request for a yield. */
  accepts?: boolean
  /** The Full Control mode the server holds. */
  fullControl?: FullControlMode
  /** When set, the top of the stack is an ability of that name (empty: its source is hidden). */
  ability?: string
}

/** `objects` with `top` turned into an ability named `name`, or unchanged when either is missing. */
function asAbility(
  objects: PlayState['objectsById'],
  top: ObjectId | undefined,
  name: string | undefined,
): PlayState['objectsById'] {
  if (top === undefined || name === undefined) return objects
  return { ...objects, [top]: { ...must(objects[top]), kind: 'Ability', name } }
}

/** Seat 0 facing priority at `situation`, with spies for the session's answers and yields. */
function renderControls({
  step = 'DeclareBlockers',
  own = false,
  stacked = true,
  given = options(),
  accepts = true,
  fullControl = 'Off',
  ability,
}: Situation = {}) {
  const answer = vi.fn((_answer: Answer) => true)
  const yieldUntil = vi.fn((_until: YieldUntil) => accepts)
  const cancelYield = vi.fn(() => true)
  const autoYield = vi.fn((_object: number) => true)
  const table = renderTable({
    session: { answer, yieldUntil, cancelYield, autoYield },
    ui: (
      <>
        <GameTable />
        <input aria-label="A text field of the page" />
      </>
    ),
    state: (state) => {
      const view = clone(must(state.view))
      view.turn = { ...view.turn, step, active: own ? 0 : 1 }
      if (!stacked) view.stack = { count: 0, cards: [] }
      else if (stacked !== 'many') view.stack = { count: 1, cards: (view.stack.cards ?? []).slice(-1) }
      return {
        ...state,
        view,
        objectsById: asAbility(state.objectsById, view.stack.cards?.at(-1), ability),
        fullControl,
        pending: { id: 4, decision: { player: 0, kind: { Priority: given } } },
      }
    },
  })
  const primary = (): HTMLElement => primaryButton()
  const secondary = (): HTMLElement | null =>
    table.container.querySelector<HTMLElement>('[data-slot="secondary-action"]')
  const trigger = (): HTMLElement => screen.getByRole('button', { name: 'More ways to pass' })
  const card = (id: number): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`button[data-object-id="${id}"]`))
  return { ...table, answer, yieldUntil, cancelYield, autoYield, primary, secondary, trigger, card }
}

describe('how far End turn goes, in a second line of the button', () => {
  const reach = (table: { container: HTMLElement }) =>
    table.container.querySelector('[data-slot="pass-reach"]')?.textContent ?? null

  it.each<[string, Situation, string | null]>([
    ['on your own turn', { own: true, step: 'Main1', stacked: false }, 'all steps'],
    ["on another seat's turn", { step: 'Upkeep', stacked: false }, 'all steps'],
    ['in the last window, which has no more steps', { own: true, step: 'End', stacked: false }, null],
    ['over a spell, where Resolve is the way on', { own: true, step: 'Main1' }, null],
  ])('%s', (_name, situation, words) => {
    const table = renderControls(situation)
    expect(reach(table)).toBe(words)
    // The name a screen reader and voice control use stays the two words.
    expect(table.secondary()).toHaveAccessibleName(situation.own === true ? 'End turn' : 'Pass turn')
  })

  it.each<[Step, string]>([
    ['Main1', 'only you'],
    ['End', 'only you'],
  ])('says in %s that a teammate who shares the turn plays on', (step, words) => {
    const table = renderControls({ own: true, step, stacked: false })
    table.update((state) => {
      const view = clone(must(state.view))
      view.house_rules = {
        ...view.house_rules,
        teams: defaultTeams('two_headed_giant', 4),
      } as StateView['house_rules']
      return { view }
    })
    expect(reach(table)).toBe(words)
  })
})

describe('the words on the buttons', () => {
  it.each([
    ['over the spells on the stack', {}, 'Resolve Lightning Bolt'],
    ['over a stack on your own turn', { own: true }, 'Resolve Lightning Bolt'],
    [
      'on your own turn in the first main phase',
      { own: true, stacked: false, step: 'Main1' },
      'Next: Combat',
    ],
    [
      'on your own turn at the end of combat',
      { own: true, stacked: false, step: 'EndCombat' },
      'Next: Postcombat main',
    ],
    ['over a stack in the last window of your turn', { own: true, step: 'End' }, 'Resolve Lightning Bolt'],
    ['on the opponent’s turn', { stacked: false, step: 'Upkeep' }, 'Continue'],
    ['in the last window of the opponent’s turn', { stacked: false, step: 'End' }, 'Continue'],
  ] satisfies [string, Situation, string][])('%s the primary button says "%s"', (_when, situation, label) => {
    const { primary } = renderControls(situation)
    expect(primary()).toHaveTextContent(label)
    expect(primary()).toHaveAccessibleName(label)
  })

  it('never says "pass priority" where it can be seen or used as a name', () => {
    const { container, primary } = renderControls({ own: true, stacked: false, step: 'Main1' })
    const line = must(container.querySelector('[data-slot="decision-line"]'))
    expect(line.textContent).not.toMatch(/pass priority/i)
    expect(primary().getAttribute('title')).not.toMatch(/priority/i)
    expect(screen.queryByRole('button', { name: /pass priority/i })).toBeNull()
  })

  it('says to a screen reader that it passes priority, and what then happens to a spell', () => {
    const stacked = renderControls()
    expect(stacked.primary()).toHaveAttribute(
      'aria-description',
      'Passes priority; if nobody responds, Lightning Bolt resolves.',
    )
    stacked.unmount()
    const empty = renderControls({ stacked: false })
    expect(empty.primary()).toHaveAttribute('aria-description', 'Passes priority.')
  })

  it('documents Space on the primary button and Enter on "End turn", in a visible hint, a tooltip and the key shortcuts', () => {
    const { primary, secondary } = renderControls()
    const space = must(primary().querySelector('kbd'))
    expect(space).toHaveTextContent('Space')
    expect(space).not.toHaveTextContent('Enter')
    expect(space).toHaveAttribute('aria-hidden', 'true')
    expect(primary()).toHaveAttribute('title', 'Space')
    expect(primary()).toHaveAttribute('aria-keyshortcuts', 'Space')
    const enter = must(must(secondary()).querySelector('kbd'))
    expect(enter).toHaveTextContent('Enter')
    expect(enter).toHaveAttribute('aria-hidden', 'true')
    expect(must(secondary())).toHaveAttribute('title', 'Enter')
    expect(must(secondary())).toHaveAttribute('aria-keyshortcuts', 'Enter')
    // The hint is no part of the name a screen reader hears.
    expect(must(secondary())).toHaveAccessibleName('Pass turn')
    expect(primary()).toHaveAccessibleName('Resolve Lightning Bolt')
  })

  it.each([
    ['under Full Control', { fullControl: 'Held' }],
    [
      'under Full Control for the next window',
      { fullControl: 'NextWindow', own: true, stacked: false, step: 'Main1' },
    ],
  ] satisfies [string, Situation][])('says Enter passes too %s', (_where, situation) => {
    const { primary, secondary } = renderControls(situation)
    expect(must(primary().querySelector('kbd'))).toHaveTextContent('Space · Enter')
    expect(primary()).toHaveAttribute('title', 'Space or Enter')
    expect(primary()).toHaveAttribute('aria-keyshortcuts', 'Space Enter')
    expect(secondary()).toBeNull()
  })

  it('has "End turn" as a button of its own beside the primary button, which never ends the turn', () => {
    expect(renderControls().secondary()).toHaveTextContent('Pass turn')
    expect(renderControls({ stacked: false, step: 'Upkeep' }).secondary()).toHaveTextContent('Pass turn')
    expect(renderControls({ own: true, stacked: false, step: 'Main2' }).secondary()).toHaveTextContent(
      'End turn',
    )
    // Over a stack in the last window, Resolve and End turn are two buttons.
    const stacked = renderControls({ own: true, stacked: true, step: 'End' })
    expect(stacked.secondary()).toHaveTextContent('End turn')
    expect(stacked.primary()).toHaveTextContent('Resolve Lightning Bolt')
    expect(stacked.primary()).not.toBe(stacked.secondary())
  })

  it.each([
    ['Off', 'yields'],
    ['Held', 'passes once'],
  ] satisfies [FullControlMode, string][])(
    'in the last window of your turn draws only "End turn", never a primary button (Full Control %s: it %s)',
    async (fullControl, does) => {
      const { container, secondary, answer, yieldUntil, user } = renderControls({
        own: true,
        stacked: false,
        step: 'End',
        fullControl,
      })
      expect(container.querySelector('[data-slot="primary-action"]')).toBeNull()
      expect(secondary()).toHaveAccessibleName('End turn')
      await user.click(must(secondary()))
      if (does === 'yields') {
        expect(yieldUntil).toHaveBeenCalledExactlyOnceWith('EndOfTurn')
        expect(answer).not.toHaveBeenCalled()
      } else {
        expect(answer).toHaveBeenCalledExactlyOnceWith({ Priority: 'Pass' })
        expect(yieldUntil).not.toHaveBeenCalled()
      }
    },
  )

  it('keeps the Resolve slot empty once a resolved stack leaves the last window, so a second press ends nothing', () => {
    const before = renderControls({ own: true, stacked: true, step: 'End' })
    const resolve = before.primary()
    expect(resolve).toHaveTextContent('Resolve')
    before.unmount()
    const after = renderControls({ own: true, stacked: false, step: 'End' })
    expect(after.container.querySelector('[data-slot="primary-action"]')).toBeNull()
  })

  it('has one prompt, its title and a live sentence, and draws the three buttons in the controls dock', () => {
    const { container } = renderControls()
    const line = must(container.querySelector<HTMLElement>('[data-slot="decision-line"]'))
    // The buttons belong to the prompt (state, keys), but sit in the dock at the bottom right of the table.
    expect(must(line.querySelector<HTMLElement>('[data-slot="prompt-actions"]'))).toBeEmptyDOMElement()
    expect(line.querySelectorAll('button')).toHaveLength(0)
    const slot = must(
      container.querySelector<HTMLElement>('[data-region="controls"] [data-slot="pass-slot"]'),
    )
    expect(within(slot).getAllByRole('button')).toHaveLength(3)
    expect(line.querySelectorAll('[aria-live]')).toHaveLength(1)
  })
})

describe('passing', () => {
  it('answers Pass when the primary button is pressed, once', async () => {
    const { primary, answer, yieldUntil, user } = renderControls({ own: true, stacked: false, step: 'Main1' })
    await user.dblClick(primary())
    expect(answer.mock.calls).toEqual([[{ Priority: 'Pass' }]])
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('cannot be pressed when passing is not allowed, and neither can the others', async () => {
    const { primary, secondary, trigger, answer, yieldUntil, user } = renderControls({
      given: options({ playable_lands: [landInHand], can_pass: false }),
    })
    expect(primary()).toBeDisabled()
    expect(must(secondary())).toBeDisabled()
    expect(trigger()).toBeDisabled()
    await user.click(primary())
    await user.click(must(secondary()))
    expect(answer).not.toHaveBeenCalled()
    expect(yieldUntil).not.toHaveBeenCalled()
  })
})

describe('"End turn"', () => {
  it('asks the session to pass until the end of the turn, and answers nothing itself', async () => {
    const { secondary, answer, yieldUntil, user } = renderControls()
    await user.click(must(secondary()))
    expect(yieldUntil.mock.calls).toEqual([['EndOfTurn']])
    expect(answer).not.toHaveBeenCalled()
  })

  it('is asked for once per prompt, however often it is pressed, and takes the other buttons with it', async () => {
    const { primary, secondary, trigger, answer, yieldUntil, user } = renderControls()
    await user.dblClick(must(secondary()))
    expect(yieldUntil).toHaveBeenCalledTimes(1)
    expect(primary()).toBeDisabled()
    expect(must(secondary())).toBeDisabled()
    expect(trigger()).toBeDisabled()
    await user.click(primary())
    expect(answer).not.toHaveBeenCalled()
  })

  it('can be asked for again when the server sends a fresh prompt, which means it did not pass', async () => {
    const { secondary, yieldUntil, update, store, user } = renderControls()
    await user.click(must(secondary()))
    expect(must(secondary())).toBeDisabled()
    const pending = must(store.getState().pending)
    update(() => ({ pending: { ...pending, id: pending.id + 1 } }))
    await waitFor(() => expect(must(secondary())).toBeEnabled())
    await user.click(must(secondary()))
    expect(yieldUntil).toHaveBeenCalledTimes(2)
  })

  it('stays available when the session could not send the request', async () => {
    const { secondary, yieldUntil, user } = renderControls({ accepts: false })
    await user.click(must(secondary()))
    expect(yieldUntil).toHaveBeenCalledTimes(1)
    expect(must(secondary())).toBeEnabled()
    await user.click(must(secondary()))
    expect(yieldUntil).toHaveBeenCalledTimes(2)
  })
})

describe('under Full Control, which the server does not let a yield run beside', () => {
  const yieldControls = (): number =>
    document.querySelectorAll('[data-slot="secondary-action"], [data-slot="more-passing"]').length

  it.each(['NextWindow', 'Held'] satisfies FullControlMode[])(
    'offers only the primary button while the mode is %s',
    (fullControl) => {
      const { primary, secondary } = renderControls({ fullControl })
      expect(primary()).toBeEnabled()
      expect(secondary()).toBeNull()
      expect(screen.queryByRole('button', { name: 'More ways to pass' })).toBeNull()
      expect(yieldControls()).toBe(0)
    },
  )

  it('offers the yields again when the mode is off', () => {
    const { secondary, trigger } = renderControls({ fullControl: 'Off' })
    expect(secondary()).toHaveTextContent('Pass turn')
    expect(trigger()).toBeEnabled()
  })

  it('still passes once with the primary button', async () => {
    const { primary, answer, yieldUntil, user } = renderControls({ fullControl: 'Held' })
    await user.click(primary())
    expect(answer.mock.calls).toEqual([[{ Priority: 'Pass' }]])
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('takes the yield buttons away when the server turns it on, and brings them back when it turns it off', () => {
    const { secondary, update } = renderControls()
    expect(yieldControls()).toBe(2)
    update(() => ({ fullControl: 'Held' }))
    expect(secondary()).toBeNull()
    expect(yieldControls()).toBe(0)
    update(() => ({ fullControl: 'Off' }))
    expect(yieldControls()).toBe(2)
  })

  it('keeps the primary button free when the server turns it on', () => {
    const { primary, update } = renderControls({ own: true, stacked: false, step: 'Main1' })
    update(() => ({ fullControl: 'NextWindow' }))
    expect(primary()).toBeEnabled()
    expect(primary()).toHaveTextContent('Next: Combat')
  })
})

describe('the menu', () => {
  const items = async (): Promise<string[]> =>
    (await screen.findAllByRole('menuitem')).map((item) => item.textContent ?? '')

  it('is closed until it is asked for, and has two ways to pass over a stack', async () => {
    const { trigger, user } = renderControls()
    expect(screen.queryByRole('menu')).toBeNull()
    expect(trigger()).toHaveAttribute('aria-haspopup', 'menu')
    await user.click(trigger())
    expect(await items()).toEqual(['Resolve all', 'Pass until my turn'])
  })

  it('over a stack of three holds "Pass turn", while "Resolve all" stands beside the primary button', async () => {
    const { trigger, user, secondary } = renderControls({ stacked: 'many' })
    expect(secondary()).toBeNull()
    const resolveAll = must(document.querySelector<HTMLElement>('[data-slot="resolve-all"]'))
    expect(resolveAll).toHaveAccessibleName('Resolve all')
    expect(resolveAll).toHaveAttribute('aria-description', expect.stringContaining('trigger of yours'))
    await user.click(trigger())
    expect(await items()).toEqual(['Pass turn', 'Pass until my turn'])
  })

  it('keeps Enter on "End turn" and Space on the primary button over a stack of three', async () => {
    const enter = renderControls({ stacked: 'many' })
    await enter.user.keyboard('{Enter}')
    expect(enter.yieldUntil.mock.calls).toEqual([['EndOfTurn']])
    enter.unmount()
    const space = renderControls({ stacked: 'many' })
    await space.user.keyboard(' ')
    expect(space.answer.mock.calls).toEqual([[{ Priority: 'Pass' }]])
    expect(space.yieldUntil).not.toHaveBeenCalled()
  })

  it('draws no "Resolve all" under Full Control or over one spell', () => {
    const held = renderControls({ stacked: 'many', fullControl: 'Held' })
    expect(document.querySelector('[data-slot="resolve-all"]')).toBeNull()
    held.unmount()
    renderControls({ stacked: true })
    expect(document.querySelector('[data-slot="resolve-all"]')).toBeNull()
  })

  it('leaves out resolving the stack when there is none', async () => {
    const { trigger, user } = renderControls({ stacked: false, own: true, step: 'Main1' })
    await user.click(trigger())
    expect(await items()).toEqual(['Pass until my turn'])
  })

  it.each([
    ['Resolve all', 'Resolve'],
    ['Pass until my turn', 'MyTurnThrough'],
  ] satisfies [string, YieldUntil][])('"%s" asks for the yield until %s', async (name, until) => {
    const { trigger, yieldUntil, answer, user } = renderControls()
    await user.click(trigger())
    await user.click(await screen.findByRole('menuitem', { name }))
    expect(yieldUntil.mock.calls).toEqual([[until]])
    expect(answer).not.toHaveBeenCalled()
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
  })

  it.each([
    [undefined, false],
    ['', false],
    ['Soul Warden', true],
  ] as const)(
    'over a top of the stack named %o offers to always yield to it: %s',
    async (ability, offered) => {
      const { trigger, user } = renderControls({ ability })
      await user.click(trigger())
      const shown = await items()
      expect(shown.includes('Always yield to Soul Warden')).toBe(offered)
      expect(shown.some((item) => item.startsWith('Always yield'))).toBe(offered)
    },
  )

  it('"Always yield to" asks the session to yield to the ability on top, once, and answers nothing itself', async () => {
    const { trigger, autoYield, answer, user, store } = renderControls({ ability: 'Soul Warden' })
    const top = must(store.getState().view?.stack.cards?.at(-1))
    await user.click(trigger())
    const item = await screen.findByRole('menuitem', { name: 'Always yield to Soul Warden' })
    expect(item).toHaveAttribute('aria-description', expect.stringContaining('rest of the game'))
    await user.click(item)
    expect(autoYield.mock.calls).toEqual([[top]])
    expect(answer).not.toHaveBeenCalled()
    expect(primaryButton()).toBeDisabled()
  })

  it('describes each item to a screen reader', async () => {
    const { trigger, user } = renderControls()
    await user.click(trigger())
    expect(await screen.findByRole('menuitem', { name: 'Resolve all' })).toHaveAttribute(
      'aria-description',
      expect.stringContaining('on the stack now has resolved'),
    )
    expect(await screen.findByRole('menuitem', { name: 'Pass until my turn' })).toHaveAttribute(
      'aria-description',
      expect.stringContaining('only asks when you have a real choice'),
    )
  })

  it('works from the keyboard alone', async () => {
    const { trigger, yieldUntil, user } = renderControls()
    act(() => trigger().focus())
    await user.keyboard('{Enter}')
    await screen.findByRole('menu')
    await user.keyboard('{ArrowDown}{Enter}')
    await waitFor(() => expect(yieldUntil).toHaveBeenCalledTimes(1))
    expect(['Resolve', 'MyTurnThrough']).toContain(yieldUntil.mock.calls[0]?.[0])
  })

  it('asks for nothing when it is dismissed, and gives focus back to the trigger', async () => {
    const { trigger, yieldUntil, user } = renderControls()
    act(() => trigger().focus())
    await user.keyboard('{Enter}')
    await screen.findByRole('menu')
    await user.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
    expect(yieldUntil).not.toHaveBeenCalled()
    expect(trigger()).toHaveFocus()
  })
})

describe('Space', () => {
  it('presses the primary button when nothing has the keyboard', async () => {
    const { answer, yieldUntil, user } = renderControls({ own: true, stacked: false, step: 'Main1' })
    await user.keyboard(' ')
    expect(answer.mock.calls).toEqual([[{ Priority: 'Pass' }]])
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('passes once for a key held down', async () => {
    const { answer, user } = renderControls()
    await user.keyboard('{ >4/}')
    expect(answer).toHaveBeenCalledTimes(1)
  })

  it('leaves the key to a text field, so a chat line can be typed', async () => {
    const { answer, yieldUntil, user } = renderControls()
    const field = screen.getByRole('textbox', { name: 'A text field of the page' })
    await user.click(field)
    await user.keyboard('good game {Enter}')
    expect((field as HTMLInputElement).value).toBe('good game ')
    expect(answer).not.toHaveBeenCalled()
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('leaves it to a card that has focus, which plays itself, and passes nothing', async () => {
    const { card, answer, user } = renderControls({
      own: true,
      stacked: false,
      step: 'Main1',
      given: options({ playable_lands: [landInHand], can_act: true }),
    })
    act(() => card(landInHand).focus())
    await user.keyboard(' ')
    expect(answer.mock.calls).toEqual([[{ Priority: { PlayLand: landInHand } }]])
  })

  it('leaves it to the button that has focus', async () => {
    const { trigger, answer, user } = renderControls()
    act(() => trigger().focus())
    await user.keyboard(' ')
    expect(answer).not.toHaveBeenCalled()
    await screen.findByRole('menu')
  })

  it('does nothing when passing is not allowed', async () => {
    const { answer, user } = renderControls({ given: options({ can_pass: false }) })
    await user.keyboard(' ')
    expect(answer).not.toHaveBeenCalled()
  })

  it('does nothing once a yield was asked for, which the server is about to answer', async () => {
    const { secondary, answer, user } = renderControls()
    await user.click(must(secondary()))
    await user.keyboard(' ')
    expect(answer).not.toHaveBeenCalled()
  })

  it('does nothing while a modifier is held', async () => {
    const { answer, user } = renderControls()
    await user.keyboard('{Control>} {/Control}{Alt>} {/Alt}{Meta>} {/Meta}{Shift>} {/Shift}')
    expect(answer).not.toHaveBeenCalled()
  })

  it('goes with the prompt: no decision, no shortcut', async () => {
    const { answer, update, user } = renderControls()
    update(() => ({ pending: null }))
    await user.keyboard(' ')
    expect(answer).not.toHaveBeenCalled()
  })
})

describe('Enter', () => {
  it('asks the session to pass until the end of the turn, as "End turn" does, and answers nothing itself', async () => {
    const { answer, yieldUntil, user } = renderControls({ own: true, stacked: false, step: 'Main1' })
    await user.keyboard('{Enter}')
    expect(yieldUntil.mock.calls).toEqual([['EndOfTurn']])
    expect(answer).not.toHaveBeenCalled()
  })

  it.each([
    ['over the spells on the stack', { stacked: true }],
    ['in the first main phase of your turn', { own: true, stacked: false, step: 'Main1' }],
    ['at the declare blockers step', { stacked: false, step: 'DeclareBlockers' }],
    ['on the opponent’s turn', { stacked: false, step: 'Upkeep' }],
    ['in your own end step with a spell on the stack', { own: true, stacked: true, step: 'End' }],
  ] satisfies [string, Situation][])('ends the turn %s', async (_where, situation) => {
    const { answer, yieldUntil, user } = renderControls(situation)
    await user.keyboard('{Enter}')
    expect(yieldUntil.mock.calls).toEqual([['EndOfTurn']])
    expect(answer).not.toHaveBeenCalled()
  })

  it('does what the "End turn" button does: the same request once, the buttons off until the server answers', async () => {
    const { primary, secondary, trigger, yieldUntil, answer, user } = renderControls()
    await user.keyboard('{Enter}{Enter}')
    expect(yieldUntil).toHaveBeenCalledTimes(1)
    expect(primary()).toBeDisabled()
    expect(must(secondary())).toBeDisabled()
    expect(trigger()).toBeDisabled()
    await user.keyboard(' ')
    expect(answer).not.toHaveBeenCalled()
  })

  it('may ask again after the session refused to send, since nothing went out', async () => {
    const { yieldUntil, user } = renderControls({ accepts: false })
    await user.keyboard('{Enter}')
    await user.keyboard('{Enter}')
    expect(yieldUntil).toHaveBeenCalledTimes(2)
  })

  it('asks once for a key held down', async () => {
    const { yieldUntil, user } = renderControls()
    await user.keyboard('{Enter>4/}')
    expect(yieldUntil).toHaveBeenCalledTimes(1)
  })

  it('asks for the end-of-turn yield in the last window of your turn, as "End turn" there does', async () => {
    const { answer, yieldUntil, user } = renderControls({ own: true, stacked: false, step: 'End' })
    await user.keyboard('{Enter}')
    expect(yieldUntil).toHaveBeenCalledExactlyOnceWith('EndOfTurn')
    expect(answer).not.toHaveBeenCalled()
  })

  it.each([
    ['under Full Control', { fullControl: 'Held' }],
    ['under Full Control for the next window', { fullControl: 'NextWindow' }],
  ] satisfies [string, Situation][])('passes once, like Space, %s', async (_where, situation) => {
    const { answer, yieldUntil, user } = renderControls(situation)
    await user.keyboard('{Enter}')
    expect(answer.mock.calls).toEqual([[{ Priority: 'Pass' }]])
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('is a pass once the server turns Full Control on while the prompt is open', async () => {
    const { answer, yieldUntil, update, user } = renderControls({ stacked: false, step: 'Upkeep' })
    update(() => ({ fullControl: 'Held' }))
    await user.keyboard('{Enter}')
    expect(answer).toHaveBeenCalledTimes(1)
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('leaves the key to a text field, so a chat line can be sent', async () => {
    const { answer, yieldUntil, user } = renderControls()
    const field = screen.getByRole('textbox', { name: 'A text field of the page' })
    await user.click(field)
    await user.keyboard('good game{Enter}')
    expect(answer).not.toHaveBeenCalled()
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('leaves it to a card that has focus, which plays itself, and asks for nothing', async () => {
    const { card, answer, yieldUntil, user } = renderControls({
      own: true,
      stacked: false,
      step: 'Main1',
      given: options({ playable_lands: [landInHand], can_act: true }),
    })
    act(() => card(landInHand).focus())
    await user.keyboard('{Enter}')
    expect(answer.mock.calls).toEqual([[{ Priority: { PlayLand: landInHand } }]])
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('leaves it to the button that has focus, which is pressed instead', async () => {
    const { secondary, answer, yieldUntil, user } = renderControls()
    act(() => must(secondary()).focus())
    await user.keyboard('{Enter}')
    // The button was pressed by the browser's own Enter, once, and the table's key did not press it a second time.
    expect(yieldUntil).toHaveBeenCalledTimes(1)
    expect(answer).not.toHaveBeenCalled()
  })

  it('does nothing when passing is not allowed', async () => {
    const { answer, yieldUntil, user } = renderControls({ given: options({ can_pass: false }) })
    await user.keyboard('{Enter}')
    expect(answer).not.toHaveBeenCalled()
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it.each([
    ['Control', '{Control>}{Enter}{/Control}'],
    ['Alt', '{Alt>}{Enter}{/Alt}'],
    ['Meta', '{Meta>}{Enter}{/Meta}'],
    ['Shift', '{Shift>}{Enter}{/Shift}'],
  ])('does nothing with %s held, so there is no Shift+Enter', async (_name, keys) => {
    const { answer, yieldUntil, user } = renderControls()
    await user.keyboard(keys)
    expect(answer).not.toHaveBeenCalled()
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('goes with the prompt: no decision, no shortcut', async () => {
    const { yieldUntil, update, user } = renderControls()
    update(() => ({ pending: null }))
    await user.keyboard('{Enter}')
    expect(yieldUntil).not.toHaveBeenCalled()
  })

  it('can ask again for a fresh prompt, which means the last request did not pass', async () => {
    const { yieldUntil, update, store, user } = renderControls()
    await user.keyboard('{Enter}')
    const pending = must(store.getState().pending)
    update(() => ({ pending: { ...pending, id: pending.id + 1 } }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Pass turn' })).toBeEnabled())
    await user.keyboard('{Enter}')
    expect(yieldUntil).toHaveBeenCalledTimes(2)
  })
})

describe('the key legend in the menu', () => {
  it('names Space and Enter beside the other ways to pass, for the eye only', async () => {
    const { trigger, user } = renderControls()
    await user.click(trigger())
    await screen.findByRole('menu')
    const legend = must(document.querySelector('[data-slot="key-legend"]'))
    expect(legend).toHaveTextContent('Space passes once, Enter ends the turn')
    expect(legend).toHaveAttribute('aria-hidden', 'true')
    expect(screen.getAllByRole('menuitem')).toHaveLength(2)
  })

  it('is not in the page while the menu is closed, nor under Full Control, which has no menu', async () => {
    renderControls({ fullControl: 'Held' })
    expect(document.querySelector('[data-slot="key-legend"]')).toBeNull()
  })
})
