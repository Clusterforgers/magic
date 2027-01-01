// Goal: the keys of a decision work in its home: A moves the focus to the answers, Enter with nothing focused presses the primary answer, Space on a chosen card does too, Escape hides a window before it cancels, a Tab ring runs answers → detail → lit objects and round; and a player target is pressed on its pod, which wears the legal mark, while a pointed stack item lights its source and targets.
import { act, fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { Answer } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { fixtureGame } from '../dev/devGame'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'
import { focusAnswers, litObjects, nextInRing } from './homeKeys'

function table(prompt: string, viewport = { width: 1400, height: 900 }, seats = 2) {
  const game = fixtureGame({ seats, board: seats === 2 ? 'duel' : undefined, prompt })
  const answer = vi.fn((_answer: Answer) => true)
  render(
    <GameContext value={{ ...game, session: { ...game.session, answer } }}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  return { answer, user: userEvent.setup(), game }
}

describe('nextInRing', () => {
  it.each([
    [['a', 'b', 'c'], 'a', false, 'b'],
    [['a', 'b', 'c'], 'c', false, 'a'],
    [['a', 'b', 'c'], 'a', true, 'c'],
    [['a', 'b', 'c'], 'x', false, null],
    [[], 'a', false, null],
  ] as const)('in %j from %s (back: %s) is %s', (ring, current, back, next) => {
    expect(nextInRing(ring, current, back)).toBe(next)
  })
})

describe('the keys of a decision', () => {
  it('moves the focus to the answers with A, and presses the primary with Enter when nothing is focused', async () => {
    const { answer, user } = table('ask-may')
    await user.keyboard('a')
    const primary = must(document.querySelector('[data-coach="ask.primary"]'))
    expect(primary).toHaveFocus()
    act(() => (document.activeElement as HTMLElement).blur())
    await user.keyboard('{Enter}')
    expect(answer).toHaveBeenCalledTimes(1)
  })

  it.each([
    ['an attack', 'attack', true],
    // Two cards are asked for: with one the answer is not open.
    ['an unfinished discard', 'discard', false],
  ])('takes Space on a chosen card as the answer of %s where it is open', async (_what, prompt, open) => {
    const { answer, user } = table(prompt)
    const card = must(litObjects().find((one) => one.closest('[data-area="opponents"]') === null))
    const now = () =>
      must(document.querySelector<HTMLElement>(`button[data-object-id="${must(card.dataset['objectId'])}"]`))
    act(() => card.focus())
    await user.keyboard(' ')
    expect(now().dataset['highlight']).toBe('selected')
    expect(answer).not.toHaveBeenCalled()
    act(() => now().focus())
    await user.keyboard(' ')
    expect(answer).toHaveBeenCalledTimes(open ? 1 : 0)
    if (!open) expect(now().dataset['highlight']).toBe('legal')
  })

  it.each([
    ['a desktop', { width: 1400, height: 900 }],
    ['a phone', { width: 390, height: 844 }],
  ])('moves the focus to Keep with A, and answers an opening hand with K and M, on %s', async (_at, size) => {
    const { answer, user } = table('mulligan', size)
    await user.keyboard('a')
    expect(document.activeElement).toHaveAccessibleName('Keep')
    await user.keyboard('m')
    expect(answer).toHaveBeenLastCalledWith({ Mulligan: 'Mulligan' })
  })

  it.each([
    ['modes', 'mode', { width: 390, height: 844 }],
    ['modes', 'mode', { width: 1400, height: 900 }],
    ['modes', 'mode', { width: 1000, height: 720 }],
    ['cards', 'cards-graveyard', { width: 390, height: 844 }],
    ['cards', 'cards-graveyard', { width: 1000, height: 720 }],
  ])('lands with A on the first of the %s of %s at %o, wherever they stand', async (_what, prompt, size) => {
    const { user } = table(prompt, size)
    await user.keyboard('a')
    const at = must(document.activeElement)
    expect(at).not.toHaveAccessibleName(/^(Cancel|Undo|View table)/)
    expect(at.closest('[data-slot="prompt-choices"], [data-slot="choice-overlay"]')).not.toBeNull()
  })

  it.each([2, 3, 4])(
    'lands with A on a target of a phone at %i seats, not on Cancel or yourself',
    async (seats) => {
      const { user } = table('targets', { width: 390, height: 844 }, seats)
      await user.keyboard('a')
      const at = must(document.activeElement)
      // With more seats the pictures of the creatures on the boards a phone folds stand before the players.
      expect(at.matches('[data-slot="player-answers"] button, button[data-candidate]')).toBe(true)
      if (seats === 2) expect(at.closest('[data-slot="player-answers"]')).not.toBeNull()
      expect(at).not.toHaveAccessibleName(/^(Cancel|Undo|View table)|\(you\)/)
    },
  )

  it('keeps an opening hand with K', async () => {
    const { answer, user } = table('mulligan')
    await user.keyboard('k')
    expect(answer).toHaveBeenLastCalledWith({ Mulligan: 'Keep' })
  })

  it.each([
    ['the primary answer over what takes a choice back', 'attack', 'Choose all attackers'],
    ['the first mode, not what backs out', 'mode', /^(?!Cancel)/],
    ['the first player of a target question', 'targets', /\(you\)|Alice|Bo/],
  ])('lands with A on %s', async (_what, prompt, name) => {
    const { user } = table(prompt)
    await user.keyboard('a')
    expect(document.activeElement).toHaveAccessibleName(name)
    expect(document.activeElement).not.toHaveAttribute('data-slot', 'undo')
  })

  it('chooses a player with the number key its button shows', async () => {
    const { answer, user } = table('targets', { width: 1400, height: 900 }, 4)
    const button = must(document.querySelector<HTMLElement>('[data-coach="ask"] [aria-keyshortcuts="2"]'))
    expect(button).toHaveTextContent('2')
    await user.keyboard('2')
    expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: [{ Player: expect.any(Number) }] } })
  })

  it('hides a window with Escape before Escape cancels', async () => {
    const { answer, user } = table('mode-two', { width: 1100, height: 800 })
    const window = (): HTMLElement =>
      must(document.querySelector<HTMLElement>('[data-slot="decision-window"]'))
    await user.keyboard('{Escape}')
    expect(window()).toHaveAttribute('data-peek')
    expect(answer).not.toHaveBeenCalled()
    await user.keyboard('{Escape}')
    expect(answer).toHaveBeenCalledWith('Undo')
  })

  it('runs Tab from the answers to the lit cards of the table and round during a board choice', async () => {
    const { user } = table('targets-two')
    await user.keyboard('a')
    const lit = [...document.querySelectorAll<HTMLElement>('[data-area] button[data-highlight="legal"]')]
    expect(lit.length).toBeGreaterThan(0)
    for (let step = 0; step < 40 && !lit.includes(document.activeElement as HTMLElement); step += 1)
      await user.keyboard('{Tab}')
    expect(lit).toContain(document.activeElement)
  })
})

describe('A while only a way back is there', () => {
  it('waits for the choices, which load apart, and takes the first', async () => {
    const home = document.createElement('div')
    home.dataset['coach'] = 'ask'
    home.innerHTML = '<div data-slot="prompt-actions"><button data-slot="undo">Cancel</button></div>'
    document.body.append(home)
    focusAnswers()
    await new Promise((done) => setTimeout(done, 80))
    expect(document.activeElement).toBe(document.body)
    home.insertAdjacentHTML(
      'afterbegin',
      '<div data-slot="prompt-choices"><button>Draw a card</button></div>',
    )
    await new Promise((done) => setTimeout(done, 80))
    expect(document.activeElement).toHaveTextContent('Draw a card')
    home.remove()
  })
})

describe('A at a Confirm that waits for the press before it', () => {
  const frames = () => new Promise((done) => setTimeout(done, 80))
  it.each([
    ['once it takes presses', 'opens', 'Confirm'],
    ['never once its question has gone', 'goes', null],
  ])('lands on it %s, and on no land before', async (_what, then, name) => {
    const home = document.createElement('div')
    home.dataset['coach'] = 'ask'
    home.dataset['decisionId'] = '1'
    home.innerHTML =
      '<div data-slot="prompt-choices"><button>Plains</button></div>' +
      '<div data-slot="prompt-actions"><button data-variant="default" data-waiting="true" disabled>Confirm</button></div>'
    document.body.append(home)
    const confirm = must(home.querySelector<HTMLButtonElement>('[data-waiting]'))
    expect(focusAnswers()).toBe(true)
    await frames()
    expect(document.activeElement).toBe(document.body)
    if (then === 'goes') home.dataset['decisionId'] = '2'
    delete confirm.dataset['waiting']
    confirm.disabled = false
    await frames()
    expect(document.activeElement === document.body ? null : document.activeElement?.textContent).toBe(name)
    home.remove()
  })
})

describe('the focus when a question opens', () => {
  const frames = () => act(() => new Promise((done) => setTimeout(done, 400)))
  const ask = (game: ReturnType<typeof fixtureGame>, from: ReturnType<typeof fixtureGame>) =>
    act(() => {
      const pending = must(from.session.store.getState().pending)
      game.session.store.setState({ pending: { ...pending, id: pending.id + 100 } })
    })

  it.each([
    ['lets go of a card the question does not take', 'targets', false, 'body'],
    ['stays on a card the question takes', 'targets', true, 'card'],
    ['stays on any card at priority', 'priority', false, 'card'],
  ])('%s', async (_what, prompt, lit, where) => {
    const { game } = table('priority')
    const next = fixtureGame({ seats: 2, board: 'duel', prompt })
    const legal = new Set(
      prompt === 'targets'
        ? (
            must(next.session.store.getState().pending).decision.kind as unknown as {
              ChooseTargets: { legal: { Object?: { id: number } }[] }
            }
          ).ChooseTargets.legal.map((target) => target.Object?.id)
        : litObjects().map((card) => Number(card.dataset['objectId'])),
    )
    const card = must(
      [...document.querySelectorAll<HTMLElement>('[data-area] button[data-object-id]')].find(
        (each) => legal.has(Number(each.dataset['objectId'])) === lit,
      ),
    )
    act(() => card.focus())
    ask(game, next)
    await frames()
    expect(document.activeElement === document.body ? 'body' : 'card').toBe(where)
  })
})

describe('a player target on the table', () => {
  it('is pressed on its pod, which wears the legal mark, and answers at once for one target', async () => {
    const { answer, user, game } = table('targets', { width: 1400, height: 900 }, 4)
    const pending = must(game.session.store.getState().pending)
    const legal = (pending.decision.kind as unknown as { ChooseTargets: { legal: Answer[] } }).ChooseTargets
      .legal
    const seat = legal.flatMap((target) =>
      typeof target === 'object' && target !== null && 'Player' in target ? [target.Player as number] : [],
    )[0]
    const pod = must(document.querySelector<HTMLElement>(`[data-seat="${must(seat)}"][data-defender]`))
    expect(document.querySelector('[data-board-choice="ChooseTargets"]')).not.toBeNull()
    await user.click(pod)
    expect(answer).toHaveBeenCalledWith({ ChooseTargets: { Targets: [{ Player: seat }] } })
  })
})

describe('a pointed stack item', () => {
  it('lights its targets on the table and shows its preview while focused or hovered', () => {
    let creature = 0
    renderTable({
      seats: 4,
      state: (state) => {
        const view = clone(must(state.view))
        creature = must(view.objects.find((o) => o.zone === 'Battlefield' && o.types.includes('Creature'))).id
        const top = must(view.objects.find((o) => o.id === view.stack.cards?.at(-1)))
        top.targets = [[{ Object: { id: creature, counter: 0 } }]]
        return { ...state, view, objectsById: Object.fromEntries(view.objects.map((o) => [o.id, o])) }
      },
    })
    const marks = (): string => document.querySelector('[data-slot="ask-marks"]')?.textContent ?? ''
    expect(marks()).not.toContain(`[data-object-id='${creature}']`)
    fireEvent.focus(must(document.querySelector<HTMLElement>('[data-stack-chip]')))
    expect(marks()).toContain(`button[data-object-id='${creature}'][data-size]{outline:3px solid`)
    expect(screen.queryByTestId('card-preview')).not.toBeNull()
  })
})
