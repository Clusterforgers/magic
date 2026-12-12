// Goal: during the opening hands of a table whose teams share their turns (CR 805.3a) a seat may open each living teammate still deciding or bottoming, see their hand and send Suggest keep, Suggest mulligan or exactly the owed cards; the teammate reads the advice beside their own answers while it still fits their decision (the same mulligan and kind), and Use suggestion picks its cards; nothing at a Teams table, for an opponent, for a teammate who is done or out of the opening, on a phone and on a desktop.
import { screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { ConsultNote, PlayState } from '@/play/store'
import { initialPlayState } from '@/play/store'
import type {
  MulliganStatus,
  ObjectId,
  OpeningAdvice,
  PlayerId,
  StateView,
  TeamMode,
} from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { adviceText, consultable, currentAdvice, declaresAfter } from './consult'

const hand = must(buildFixture({ seats: 4 }).view.players[0]?.hand.cards)

interface Opening {
  mode?: TeamMode
  /** Each seat's status, from seat 0. */
  status?: MulliganStatus[]
  stage?: StateView['stage']
  advice?: Record<PlayerId, ConsultNote>
  /** The starting player. */
  first?: PlayerId
}

/** Seat 0's state at a four-seat table, teams 0+2 and 1+3, in the opening hands; seat 2 sees its teammate's hand. */
function openingState(
  state: PlayState,
  { mode = 'two_headed_giant', status = [], stage = 'Mulligan', advice = {}, first = 0 }: Opening,
) {
  const view = clone(must(state.view))
  view.stage = stage
  view.first_player = first
  view.house_rules = { ...view.house_rules, teams: { mode, seats: [0, 1, 0, 1] } }
  for (const player of view.players) {
    player.mulligan = status[player.seat] ?? 'Kept'
    player.mulligans = 0
  }
  must(view.players[2]).hand = { ...must(view.players[2]).hand, cards: [...hand], count: hand.length }
  return { ...state, view, pending: null, advice }
}

describe('consultable', () => {
  const base = (): PlayState =>
    ({ ...initialPlayState(), ...buildFixture({ seats: 4 }), seat: 0 }) as PlayState
  it.each<[string, Opening, PlayerId[]]>([
    ['a deciding teammate', { status: ['Kept', 'Deciding', 'Deciding', 'Deciding'] }, [2]],
    ['a bottoming teammate', { status: ['Kept', 'Kept', { Bottoming: 2 }, 'Kept'] }, [2]],
    ['a teammate who kept', { status: ['Deciding', 'Deciding', 'Kept', 'Deciding'] }, []],
    ['shared team turns', { mode: 'shared_turns', status: ['Kept', 'Kept', 'Deciding', 'Kept'] }, [2]],
    [
      'a teammate whose team declares after the starting team',
      { first: 1, status: ['Kept', 'Deciding', 'Deciding', 'Kept'] },
      [],
    ],
    [
      'a teammate once the starting team kept',
      { first: 1, status: ['Kept', 'Kept', 'Deciding', 'Kept'] },
      [2],
    ],
    ['a Teams table', { mode: 'teams', status: ['Kept', 'Deciding', 'Deciding', 'Deciding'] }, []],
    ['after the opening', { stage: 'Turns', status: ['Kept', 'Kept', 'Deciding', 'Kept'] }, []],
  ])('of %s', (_, opening, want) => {
    expect(consultable(openingState(base(), opening))).toEqual(want)
  })

  it('keeps advice only while it fits the decision', () => {
    const note = (advice: OpeningAdvice, mulligans = 0): Record<PlayerId, ConsultNote> => ({
      0: { from: 2, advice, mulligans },
    })
    const at = (status: MulliganStatus, advice: Record<PlayerId, ConsultNote>) =>
      currentAdvice(openingState(base(), { status: [status, 'Kept', 'Kept', 'Kept'], advice }), 0)
    expect(at('Deciding', note('Keep'))?.advice).toBe('Keep')
    expect(at('Deciding', note('Keep', 1))).toBeNull()
    expect(at({ Bottoming: 1 }, note('Keep'))).toBeNull()
    expect(at({ Bottoming: 1 }, note({ Bottom: [5] }))?.advice).toEqual({ Bottom: [5] })
    expect(at({ Bottoming: 2 }, note({ Bottom: [5] }))).toBeNull()
    expect(at('Kept', note('Mulligan'))).toBeNull()
  })

  it('says the advice in words', () => {
    const card = (id: ObjectId) => `Card ${id}`
    expect(adviceText('Keep', 'Ana', false, card)).toBe('Ana suggests keeping.')
    expect(adviceText('Mulligan', 'You', true, card)).toBe('You suggested a mulligan.')
    expect(adviceText({ Bottom: [1, 2, 3] }, 'Ana', false, card)).toBe(
      'Ana suggests bottoming Card 1, Card 2 and Card 3.',
    )
  })
})

describe.each([
  ['desktop', { width: 1600, height: 1000 }],
  ['phone', { width: 390, height: 844 }],
])('on a %s', (_, viewport) => {
  function table(opening: Opening) {
    const consult = vi.fn((_to: PlayerId, _advice: OpeningAdvice) => true)
    const harness = renderTable({
      seats: 4,
      session: { consult },
      options: { viewport },
      state: (state) => openingState(state, opening),
    })
    return { ...harness, consult }
  }

  it('advises a deciding teammate to keep or take a mulligan', async () => {
    const { user, consult } = table({ status: ['Kept', 'Deciding', 'Deciding', 'Deciding'] })
    const advise = screen.getAllByRole('button', { name: /^Advise / })
    expect(advise).toHaveLength(1)
    await user.click(must(advise[0]))
    const panel = await screen.findByRole('dialog')
    // The panel loads once it first opens.
    await within(panel).findByRole('button', { name: 'Suggest keep' })
    expect(within(panel).getAllByRole('listitem')).toHaveLength(hand.length)
    await user.click(within(panel).getByRole('button', { name: 'Suggest keep' }))
    await user.click(within(panel).getByRole('button', { name: 'Suggest mulligan' }))
    expect(consult.mock.calls).toEqual([
      [2, 'Keep'],
      [2, 'Mulligan'],
    ])
  })

  it('suggests exactly the cards a bottoming teammate owes', async () => {
    const { user, consult } = table({ status: ['Kept', 'Kept', { Bottoming: 2 }, 'Kept'] })
    await user.click(screen.getByRole('button', { name: /^Advise / }))
    const panel = await screen.findByRole('dialog')
    const send = await within(panel).findByRole('button', { name: 'Suggest 0 of 2' })
    expect(send).toBeDisabled()
    const cards = within(panel).getAllByRole('button', { pressed: false })
    await user.click(must(cards[0]))
    await user.click(must(cards[1]))
    // A third card is past what is owed.
    await user.click(must(cards[2]))
    await user.click(within(panel).getByRole('button', { name: 'Suggest 2 of 2' }))
    expect(consult).toHaveBeenCalledWith(2, { Bottom: [hand[0], hand[1]] })
  })

  it.each<[string, Opening]>([
    ['a Teams table', { mode: 'teams', status: ['Kept', 'Deciding', 'Deciding', 'Deciding'] }],
    ['a teammate who kept', { status: ['Deciding', 'Deciding', 'Kept', 'Deciding'] }],
  ])('offers no advice at %s', (_, opening) => {
    table(opening)
    expect(screen.queryByRole('button', { name: /^Advise / })).toBeNull()
  })

  it("shows the teammate's advice beside the keep and the bottom, and Use suggestion picks its cards", async () => {
    const harness = renderTable({
      seats: 4,
      options: { viewport },
      state: (state) => ({
        ...openingState(state, {
          status: ['Deciding', 'Kept', 'Kept', 'Kept'],
          advice: { 0: { from: 2, advice: 'Keep', mulligans: 0 } },
        }),
        pending: {
          id: 3,
          decision: {
            player: 0,
            kind: {
              Mulligan: {
                hand,
                mulligans_taken: 0,
                can_mulligan: true,
                free_mulligans: 0,
                bottom_if_keep: 0,
                bottom_if_mulligan: 1,
              },
            },
          },
        },
      }),
    })
    expect(screen.getAllByText(/suggests keeping\.$/).length).toBeGreaterThan(0)
    harness.update((state) => ({
      ...openingState(state, {
        status: [{ Bottoming: 1 }, 'Kept', 'Kept', 'Kept'],
        advice: { 0: { from: 2, advice: { Bottom: [must(hand[1])] }, mulligans: 0 } },
      }),
      pending: { id: 4, decision: { player: 0, kind: { BottomCards: { hand, count: 1 } } } },
    }))
    expect(screen.getByText(/suggests bottoming/)).toBeInTheDocument()
    await harness.user.click(screen.getByRole('button', { name: 'Use suggestion' }))
    expect(screen.getByRole('button', { name: 'Confirm' })).toBeEnabled()
  })
})

describe('declaresAfter', () => {
  const base = (): PlayState =>
    ({ ...initialPlayState(), ...buildFixture({ seats: 4 }), seat: 0 }) as PlayState
  it.each<[string, Opening, (number | null)[]]>([
    [
      'the starting team first',
      { first: 1, status: ['Deciding', 'Deciding', 'Deciding', 'Deciding'] },
      [1, null, 1, null],
    ],
    [
      'the other team once it kept',
      { first: 1, status: ['Deciding', 'Kept', 'Deciding', 'Kept'] },
      [null, null, null, null],
    ],
    [
      'a bottoming seat at once',
      { first: 0, status: [{ Bottoming: 1 }, 'Deciding', 'Deciding', 'Kept'] },
      [null, 0, null, null],
    ],
    [
      'every seat at a Teams table',
      { mode: 'teams', status: ['Deciding', 'Deciding', 'Deciding', 'Deciding'] },
      [null, null, null, null],
    ],
  ])('waits for %s', (_, opening, want) => {
    const { view } = openingState(base(), opening)
    expect([0, 1, 2, 3].map((seat) => declaresAfter(view, seat))).toEqual(want)
  })
})
