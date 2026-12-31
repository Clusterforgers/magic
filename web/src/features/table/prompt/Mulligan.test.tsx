/** Goal: for every number of mulligans taken and every opening-hand progress of the other seats, the Mulligan prompt says in plain words how many cards keeping and another mulligan leave to play with, names the seats still deciding, and answers Keep or Mulligan by click or key (Mulligan only while allowed) without hiding or marking the hand strip, while the hand is drawn large under the buttons. */
import { act, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { Answer, MulliganOptions, MulliganStatus, ObjectId } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from '../dev/fixture'
import { decidingText, mulliganText, shortMulliganText } from './mulliganText'

const hand = must(buildFixture({ seats: 2 }).view.players[0]?.hand.cards)
const options = (over: Partial<MulliganOptions> = {}): MulliganOptions => ({
  hand,
  mulligans_taken: 0,
  can_mulligan: true,
  free_mulligans: 0,
  bottom_if_keep: 0,
  bottom_if_mulligan: 1,
  ...over,
})

interface Others {
  /** The mulligan progress of each other seat, from seat 1. */
  status?: MulliganStatus[]
  /** Seats that have lost already. */
  lost?: number[]
  /** The viewer's own progress. */
  own?: MulliganStatus
}

/** The table of seat 0 (of `seats`) facing the Mulligan decision, with an `answer` spy that accepts everything. */
function renderMulligan(
  given: MulliganOptions,
  { status = [], lost = [], own = 'Deciding' }: Others = {},
  viewport = { width: 390, height: 844 },
) {
  const answer = vi.fn((_answer: Answer) => true)
  const table = renderTable({
    seats: Math.max(2, status.length + 1),
    session: { answer },
    // A phone keeps the decision in the strip with its waiting line; elsewhere it floats (`bossRoom.test.tsx`).
    options: { viewport },
    state: (state) => {
      const view = clone(must(state.view))
      view.stage = 'Mulligan'
      must(view.players[0]).mulligan = own
      for (const [index, progress] of status.entries()) must(view.players[index + 1]).mulligan = progress
      for (const seat of lost) must(view.players[seat]).lost = 'Conceded'
      return { ...state, view, pending: { id: 3, decision: { player: 0, kind: { Mulligan: given } } } }
    },
  })
  const card = (id: ObjectId): HTMLElement =>
    must(table.container.querySelector<HTMLElement>(`button[data-object-id="${id}"]`))
  const text = (): string =>
    must(table.container.querySelector('[data-slot="prompt-text"]')).textContent ?? ''
  const waiting = (): string | null =>
    table.container.querySelector('[data-slot="mulligan-waiting"]')?.textContent || null
  // The home's answers come first; a window over the boards repeats them.
  const keep = (): HTMLElement => must(screen.getAllByRole('button', { name: 'Keep' })[0])
  const mulligan = (): HTMLElement => must(screen.getAllByRole('button', { name: 'Mulligan' })[0])
  return { ...table, answer, card, text, waiting, keep, mulligan }
}

describe('the words', () => {
  // The counts are the engine's; the sentence says how many cards each answer leaves to play with.
  it.each<[string, Partial<MulliganOptions>, string]>([
    [
      'the first hand',
      {},
      'Keep this hand, or take a mulligan? Keep: you play with 7 cards. Mulligan: you play with 6 cards (7 dealt, 1 to the bottom).',
    ],
    [
      'the hand after one',
      { mulligans_taken: 1, bottom_if_keep: 1, bottom_if_mulligan: 2 },
      'Keep this hand, or take mulligan 2? Keep: you play with 6 cards (7 dealt, 1 to the bottom). Mulligan: you play with 5 cards (7 dealt, 2 to the bottom).',
    ],
    [
      'the hand after six',
      { mulligans_taken: 6, bottom_if_keep: 6, bottom_if_mulligan: 7 },
      'Keep this hand, or take mulligan 7? Keep: you play with 1 card (7 dealt, 6 to the bottom). Mulligan: you play with 0 cards (7 dealt, 7 to the bottom).',
    ],
    [
      'a free first one',
      { free_mulligans: 1, bottom_if_mulligan: 0 },
      'Keep this hand, or take a mulligan? Keep: you play with 7 cards. Mulligan: free, you play with 7 cards.',
    ],
    [
      'a hand where new ones are free',
      { free_mulligans: 100, bottom_if_mulligan: 0 },
      'Keep this hand, or mulligan for a new one? New hands are free: you play with 7 cards either way.',
    ],
    [
      'the ninth hand where new ones are free',
      { mulligans_taken: 8, free_mulligans: 100, bottom_if_mulligan: 0 },
      'Keep this hand, or mulligan for a new one? New hands are free: you play with 7 cards either way.',
    ],
    [
      'the last hand where new ones were free',
      { mulligans_taken: 3, free_mulligans: 100, can_mulligan: false, bottom_if_mulligan: 0 },
      'Keep this hand? Keep: you play with 7 cards. You cannot take another mulligan.',
    ],
    [
      'the hand after the free one',
      { mulligans_taken: 1, free_mulligans: 1 },
      'Keep this hand, or take mulligan 2? Keep: you play with 7 cards. Mulligan: you play with 6 cards (7 dealt, 1 to the bottom).',
    ],
    [
      'the last hand',
      { mulligans_taken: 7, can_mulligan: false, bottom_if_keep: 7 },
      'Keep this hand? Keep: you play with 0 cards (7 dealt, 7 to the bottom). You cannot take another mulligan.',
    ],
    [
      'a Paris mulligan',
      { hand_if_mulligan: 6, bottom_if_mulligan: 0 },
      'Keep this hand, or take a mulligan? Keep: you play with 7 cards. Mulligan: you play with 6 cards.',
    ],
    [
      'a Vancouver mulligan that scries',
      { hand_if_mulligan: 6, bottom_if_mulligan: 0, scry_if_keep: 1, scry_if_mulligan: 1 },
      'Keep this hand, or take a mulligan? Keep: you play with 7 cards, then scry 1. Mulligan: you play with 6 cards, then scry 1.',
    ],
    [
      'no hand',
      { hand: [], hand_if_mulligan: 0 },
      'Keep this hand, or take a mulligan? Keep: you play with 0 cards. Mulligan: you play with 0 cards (0 dealt, 1 to the bottom).',
    ],
  ])('of %s', (_name, over, words) => {
    expect(mulliganText(options(over))).toBe(words)
  })

  it.each([0, 1, 2, 3, 4, 5, 6])('never call mulligan %i free when it leaves a card less', (taken) => {
    for (const freeAllowed of [0, 1, 2]) {
      const [keep, next] = [Math.max(0, taken - freeAllowed), Math.max(0, taken + 1 - freeAllowed)]
      const text = mulliganText(
        options({
          mulligans_taken: taken,
          free_mulligans: freeAllowed,
          bottom_if_keep: keep,
          bottom_if_mulligan: next,
        }),
      )
      expect(text.includes('free')).toBe(taken < freeAllowed)
    }
  })

  it('is one polite live sentence under the name of the decision', () => {
    const { container } = renderMulligan(options())
    const line = must(container.querySelector<HTMLElement>('[data-slot="decision-line"]'))
    expect(line).toHaveTextContent('Your decision: Mulligan')
    expect(line.querySelectorAll('[aria-live]')).toHaveLength(1)
    expect(must(line.querySelector('[aria-live]'))).toHaveAttribute('aria-atomic', 'true')
  })
})

describe('the question in a phone`s two lines', () => {
  it.each([
    ['a first London mulligan', {}, 'Keep and play with 7 cards? A mulligan leaves 6.'],
    [
      'a free one',
      { free_mulligans: 1, bottom_if_mulligan: 0 },
      'Keep and play with 7 cards? A mulligan is free and leaves 7.',
    ],
    [
      'a hand where new ones are free however many were taken',
      { mulligans_taken: 5, free_mulligans: 100, bottom_if_mulligan: 0 },
      'Keep and play with 7 cards? A mulligan is a free new hand.',
    ],
    [
      'the second London mulligan',
      { mulligans_taken: 1, bottom_if_keep: 1, bottom_if_mulligan: 2 },
      'Keep and play with 6 cards? A mulligan leaves 5.',
    ],
    [
      'the last one',
      { mulligans_taken: 7, bottom_if_keep: 7, can_mulligan: false },
      'Keep and play with 0 cards? You cannot take another mulligan.',
    ],
    [
      'a Vancouver mulligan',
      { hand_if_mulligan: 6, bottom_if_mulligan: 0, scry_if_keep: 1, scry_if_mulligan: 1 },
      'Keep and play with 7 cards (scry 1)? A mulligan leaves 6 (scry 1).',
    ],
    [
      'no hand',
      { hand: [], can_mulligan: false },
      'Keep and play with 0 cards? You cannot take another mulligan.',
    ],
  ] as [string, Partial<MulliganOptions>, string][])('of %s', (_name, over, words) => {
    expect(shortMulliganText(options(over))).toBe(words)
  })
})

describe('where the opening hand is answered', () => {
  // [the window, the hand and its answers float over the table]
  it.each([
    [390, 844, false],
    [844, 390, false],
    [740, 360, false],
    [820, 1180, true],
    [1024, 600, true],
    [1400, 900, true],
  ])('at %ix%i: over the table %s, one Keep and one Stops button either way', (width, height, floats) => {
    const { container, unmount } = renderMulligan(options(), {}, { width, height })
    expect(container.querySelector('[data-opening]') !== null).toBe(floats)
    expect(screen.getAllByRole('button', { name: 'Keep' })).toHaveLength(1)
    expect(container.querySelectorAll('[data-slot="stops-button"]').length).toBeLessThanOrEqual(1)
    unmount()
  })
})

describe('who is still deciding', () => {
  const STATUSES: [MulliganStatus, boolean][] = [
    ['NeedsHand', false],
    ['Deciding', true],
    ['Mulliganing', false],
    [{ Bottoming: 2 }, true],
    ['Kept', false],
  ]

  it.each(STATUSES)('names Bo when Bo is %j: %s', (status, named) => {
    const { waiting } = renderMulligan(options(), { status: [status] })
    expect(waiting()).toBe(named ? 'Still deciding: Bo.' : null)
  })

  it.each([
    ['two seats', ['Deciding', 'Kept', 'Deciding'], 'Still deciding: Bo and Dee.'],
    ['three seats', ['Deciding', { Bottoming: 1 }, 'Deciding'], 'Still deciding: Bo, Cy and Dee.'],
    ['nobody', ['Kept', 'Mulliganing', 'NeedsHand'], null],
  ] as [string, MulliganStatus[], string | null][])('with %s', (_who, status, words) => {
    expect(renderMulligan(options(), { status }).waiting()).toBe(words)
  })

  it('leaves out a seat that has lost', () => {
    const { waiting } = renderMulligan(options(), { status: ['Deciding', 'Deciding'], lost: [1] })
    expect(waiting()).toBe('Still deciding: Cy.')
  })

  it('never names the viewer', () => {
    expect(renderMulligan(options(), { own: 'Deciding', status: ['Kept'] }).waiting()).toBeNull()
  })

  it.each([
    ['somebody decides', ['Deciding'], [], true],
    ['nobody does', ['Kept'], [], true],
    ['three answers fill the row', ['Deciding'], [9], false],
  ] as [string, MulliganStatus[], ObjectId[], boolean][])(
    'holds its place on a phone, so the answers stand still: %s',
    (_, status, powders, holds) => {
      const { container } = renderMulligan(options({ r115_powders: powders }), { status })
      expect(container.querySelector('[data-slot="mulligan-waiting"]') !== null).toBe(holds)
    },
  )

  it('follows the table as the other seats decide', () => {
    const { waiting, update } = renderMulligan(options(), { status: ['Deciding'] })
    expect(waiting()).toBe('Still deciding: Bo.')
    update((state) => {
      const view = clone(must(state.view))
      must(view.players[1]).mulligan = 'Kept'
      return { view }
    })
    expect(waiting()).toBeNull()
  })

  it.each([
    [['Bo'], 'Still deciding: Bo.'],
    [['Bo', 'Cy'], 'Still deciding: Bo and Cy.'],
    [['Bo', 'Cy', 'Dee'], 'Still deciding: Bo, Cy and Dee.'],
  ] as [string[], string][])('writes %j', (names, words) => {
    expect(decidingText(names)).toBe(words)
  })
})

describe('the hand', () => {
  it('stays in its strip with every card, unmarked and not pressable', () => {
    const { card, container } = renderMulligan(options())
    for (const id of hand) {
      expect(card(id)).toBeVisible()
      expect(card(id)).not.toHaveAttribute('data-highlight')
      expect(card(id)).not.toHaveAttribute('aria-pressed')
    }
    expect(container.querySelectorAll('[data-highlight]')).toHaveLength(0)
  })

  it('does nothing when a card is clicked, apart from previewing it', async () => {
    const { card, answer, user } = renderMulligan(options())
    await user.click(card(must(hand[0])))
    expect(answer).not.toHaveBeenCalled()
  })
})

describe('Keep and Mulligan', () => {
  it.each([
    ['Keep', 'Keep'],
    ['Mulligan', 'Mulligan'],
  ] as const)('%s answers Mulligan: %s by click', async (label, choice) => {
    const { answer, user } = renderMulligan(options())
    await user.click(must(screen.getAllByRole('button', { name: label })[0]))
    expect(answer.mock.calls).toEqual([[{ Mulligan: choice }]])
  })

  it.each([
    ['Keep', 'Enter', '{Enter}', 'Keep'],
    ['Keep', 'Space', ' ', 'Keep'],
    ['Mulligan', 'Enter', '{Enter}', 'Mulligan'],
    ['Mulligan', 'Space', ' ', 'Mulligan'],
  ] as const)('%s answers on %s from the keyboard alone', async (label, _key, keys, choice) => {
    const { answer, user, keep } = renderMulligan(options())
    act(() => keep().focus())
    if (label === 'Mulligan') await user.keyboard('{Tab}')
    expect(must(screen.getAllByRole('button', { name: label })[0])).toHaveFocus()
    await user.keyboard(keys)
    expect(answer.mock.calls).toEqual([[{ Mulligan: choice }]])
  })

  it('answers once for a double click', async () => {
    const { answer, user, keep } = renderMulligan(options())
    await user.dblClick(keep())
    expect(answer.mock.calls).toEqual([[{ Mulligan: 'Keep' }]])
  })

  it('cannot mulligan when the engine says no, but can still keep', async () => {
    const { answer, user, keep, mulligan } = renderMulligan(
      options({ mulligans_taken: 7, can_mulligan: false }),
    )
    expect(mulligan()).toBeDisabled()
    await user.click(mulligan())
    expect(answer).not.toHaveBeenCalled()
    await user.click(keep())
    expect(answer.mock.calls).toEqual([[{ Mulligan: 'Keep' }]])
  })

  it('leaves both buttons enabled while a mulligan is allowed', () => {
    const { keep, mulligan } = renderMulligan(options())
    expect(keep()).toBeEnabled()
    expect(mulligan()).toBeEnabled()
  })
})

describe('a new decision', () => {
  it('shows the new hand and count when the engine asks again after a mulligan', () => {
    const { text, update, answer } = renderMulligan(options())
    expect(text()).toBe('Keep and play with 7 cards? A mulligan leaves 6.')
    update(() => ({
      pending: {
        id: 4,
        decision: {
          player: 0,
          kind: { Mulligan: options({ mulligans_taken: 1, bottom_if_keep: 1, bottom_if_mulligan: 2 }) },
        },
      },
    }))
    expect(text()).toBe('Keep and play with 6 cards? A mulligan leaves 5.')
    expect(answer).not.toHaveBeenCalled()
  })

  it('takes the prompt away when the decision is answered elsewhere', () => {
    const { container, update } = renderMulligan(options())
    update(() => ({ pending: null }))
    expect(container.querySelector('[data-decision]')).toBeNull()
  })
})

describe('the opening hand drawn large', () => {
  it('leaves the hand to the hand dock on a phone, nothing drawn twice, and the buttons to the bar', () => {
    const { container, mulligan } = renderMulligan(options())
    expect(container.querySelector('[data-slot="opening-hand"]')).toBeNull()
    expect(container.querySelector('[data-slot="decision-window"]')).toBeNull()
    // The hand's own list: the commanders that wait before it are a list of their own.
    expect(
      container.querySelectorAll('[data-region="hand"] ul[aria-label$="\'s hand"] button[data-object-id]'),
    ).toHaveLength(hand.length)
    expect(mulligan().closest('[data-home="bar"]')).not.toBeNull()
  })
})
