/** Goal: for every number of mulligans taken and every opening-hand progress of the other seats, the Mulligan prompt says in plain words what the hand is, how many mulligans were taken and how many cards the next one puts on the bottom, names the seats still deciding, and answers Keep or Mulligan by click or key (Mulligan only while allowed) without hiding or marking the hand strip, while the hand is drawn large under the buttons. */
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
  const HEAD = 'Keep this hand of 7 cards, or take a mulligan?'
  const FREE_NEXT = 'mulligan is free: it draws 7 new cards and adds no card to the bottom of your library.'

  // The counts are the engine's: each row is what a format sends, and the sentence repeats it.
  it.each([
    [
      0,
      0,
      1,
      `${HEAD} You have not taken a mulligan yet. A mulligan draws 7 new cards, then puts 1 card on the bottom of your library.`,
    ],
    [
      1,
      1,
      2,
      `${HEAD} You have taken 1 mulligan so far. Keeping it puts 1 card on the bottom of your library. Another mulligan draws 7 new cards, then puts 2 cards on the bottom of your library.`,
    ],
    [
      2,
      2,
      3,
      `${HEAD} You have taken 2 mulligans so far. Keeping it puts 2 cards on the bottom of your library. Another mulligan draws 7 new cards, then puts 3 cards on the bottom of your library.`,
    ],
    [
      6,
      6,
      7,
      `${HEAD} You have taken 6 mulligans so far. Keeping it puts 6 cards on the bottom of your library. Another mulligan draws 7 new cards, then puts 7 cards on the bottom of your library.`,
    ],
  ])(
    'with no free mulligan, after %i taken, keeping bottoms %i and the next mulligan %i',
    (taken, keep, next, words) => {
      const text = mulliganText(
        options({
          mulligans_taken: taken,
          free_mulligans: 0,
          bottom_if_keep: keep,
          bottom_if_mulligan: next,
        }),
      )
      expect(text).toBe(words)
    },
  )

  // A format whose first mulligan is free (Commander's, CR 103.5c).
  it.each([
    [0, 0, 0, `${HEAD} You have not taken a mulligan yet. A ${FREE_NEXT}`],
    [
      1,
      0,
      1,
      `${HEAD} You have taken 1 mulligan so far (1 free). Another mulligan draws 7 new cards, then puts 1 card on the bottom of your library.`,
    ],
    [
      2,
      1,
      2,
      `${HEAD} You have taken 2 mulligans so far (1 free). Keeping it puts 1 card on the bottom of your library. Another mulligan draws 7 new cards, then puts 2 cards on the bottom of your library.`,
    ],
  ])(
    'with one free mulligan, after %i taken, keeping bottoms %i and the next mulligan %i',
    (taken, keep, next, words) => {
      const text = mulliganText(
        options({
          mulligans_taken: taken,
          free_mulligans: 1,
          bottom_if_keep: keep,
          bottom_if_mulligan: next,
        }),
      )
      expect(text).toBe(words)
    },
  )

  it('calls a mulligan free when it adds no card to the bottom, even after another free one', () => {
    const text = mulliganText(
      options({ mulligans_taken: 1, free_mulligans: 2, bottom_if_keep: 0, bottom_if_mulligan: 0 }),
    )
    expect(text).toBe(`${HEAD} You have taken 1 mulligan so far (1 free). Another ${FREE_NEXT}`)
  })

  it('never says more free mulligans were taken than the format allows', () => {
    const text = mulliganText(
      options({ mulligans_taken: 3, free_mulligans: 1, bottom_if_keep: 2, bottom_if_mulligan: 3 }),
    )
    expect(text).toContain('You have taken 3 mulligans so far (1 free).')
  })

  it.each([
    [0, 'Keep this hand of 7 cards? You have taken 7 mulligans so far. You cannot take another.'],
    [
      7,
      'Keep this hand of 7 cards? You have taken 7 mulligans so far. Keeping it puts 7 cards on the bottom of your library. You cannot take another.',
    ],
  ])('says a mulligan is no longer possible when it is not (keeping bottoms %i)', (keep, words) => {
    const text = mulliganText(
      options({
        mulligans_taken: 7,
        can_mulligan: false,
        bottom_if_keep: keep,
        bottom_if_mulligan: keep + 1,
      }),
    )
    expect(text).toBe(words)
  })

  it.each([
    [
      0,
      'Keep this hand, or take a mulligan? You have not taken a mulligan yet. A mulligan draws a new hand, then puts 1 card on the bottom of your library.',
    ],
    [
      1,
      'Keep this hand of 1 card, or take a mulligan? You have not taken a mulligan yet. A mulligan draws 1 new card, then puts 1 card on the bottom of your library.',
    ],
    [
      5,
      'Keep this hand of 5 cards, or take a mulligan? You have not taken a mulligan yet. A mulligan draws 5 new cards, then puts 1 card on the bottom of your library.',
    ],
  ])('writes a hand of %i cards', (size, words) => {
    expect(mulliganText(options({ hand: hand.slice(0, size) }))).toBe(words)
  })

  it.each([
    [
      'a Paris mulligan',
      { hand_if_mulligan: 6, bottom_if_mulligan: 0 },
      'A mulligan deals a smaller hand of 6 cards and puts nothing on the bottom of your library.',
    ],
    [
      'a Vancouver mulligan that scries',
      { hand_if_mulligan: 6, bottom_if_mulligan: 0, scry_if_keep: 1, scry_if_mulligan: 1 },
      'Keeping it also scries 1. A mulligan deals a smaller hand of 6 cards and puts nothing on the bottom of your library then scries 1.',
    ],
    [
      'a London mulligan that scries on keeping',
      { scry_if_keep: 2 },
      'Keeping it also scries 2. A mulligan draws 7 new cards, then puts 1 card on the bottom of your library.',
    ],
  ])('names the hand and the scry of %s', (_style, over, tail) => {
    expect(mulliganText(options(over))).toContain(tail)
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
    ['a first London mulligan', {}, 'Keep 7 cards? A mulligan puts 1 card on the bottom.'],
    ['a free one', { free_mulligans: 1, bottom_if_mulligan: 0 }, 'Keep 7 cards? A mulligan is free.'],
    [
      'the second London mulligan',
      { mulligans_taken: 1, bottom_if_keep: 1, bottom_if_mulligan: 2 },
      'Keep 7 cards and put 1 card on the bottom? Another mulligan puts 2 cards on the bottom.',
    ],
    [
      'the last one',
      { mulligans_taken: 7, bottom_if_keep: 7, can_mulligan: false },
      'Keep 7 cards and put 7 cards on the bottom? You cannot take another mulligan.',
    ],
    [
      'a Vancouver mulligan',
      { hand_if_mulligan: 6, bottom_if_mulligan: 0, scry_if_keep: 1, scry_if_mulligan: 1 },
      'Keep 7 cards and scry 1? A mulligan deals 6 cards, then scries 1.',
    ],
    ['no hand', { hand: [], can_mulligan: false }, 'Keep this hand? You cannot take another mulligan.'],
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
    expect(text()).toBe('Keep 7 cards? A mulligan puts 1 card on the bottom.')
    update(() => ({
      pending: {
        id: 4,
        decision: {
          player: 0,
          kind: { Mulligan: options({ mulligans_taken: 1, bottom_if_keep: 1, bottom_if_mulligan: 2 }) },
        },
      },
    }))
    expect(text()).toContain('Keep 7 cards and put 1 card on the bottom?')
    expect(text()).toContain('puts 2 cards on the bottom')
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
