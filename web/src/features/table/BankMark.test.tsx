// Goal: a seat's timer bank shows beside its name in every pod form (panel, one-line pod, tile), says nothing while empty, reads in words, and turns to "used" for a few seconds when the count drops so every seat sees a spent extension; a press, the mouse or the keyboard says what a timeout is, but in a tile, which is one button.
import { act, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactElement } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { withBank } from '@/play/view'
import type { PlayState } from '@/play/store'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { BankMark, SPENT_MS } from './BankMark'
import { bankText, TIMEOUT_WORDS } from './bankText'
import { SeatPanel } from './SeatPanel'
import { SeatTile } from './SeatTile'
import { CombatProviders } from './combat/CombatProviders'

afterEach(() => vi.useRealTimers())

const setBank =
  (seat: number, bank: number) =>
  (state: PlayState): Partial<PlayState> => ({ view: withBank(must(state.view), seat, bank) })

const marks = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('[data-slot="bank-mark"]')]

describe('bankText', () => {
  it.each([
    [1, false, '1 timeout left'],
    [3, false, '3 timeouts left'],
    [0, true, 'Timeout used, 0 timeouts left'],
  ])('bank %i spent %s reads %s', (bank, spent, words) => {
    expect(bankText(bank, spent)).toBe(words)
  })
})

describe.each<[string, string, (seat: number) => ReactElement]>([
  ['panel', 'button', (seat: number) => <SeatPanel seat={seat} variant="panel" />],
  ['line', 'button', (seat: number) => <SeatPanel seat={seat} variant="line" />],
  ['tile', 'img', (seat: number) => <SeatTile seat={seat} focused={false} onFocusSeat={() => undefined} />],
])('the bank mark in a %s', (_name, role, pod) => {
  const show = () =>
    renderTable({
      fixture: buildFixture({ seats: 3 }),
      ui: <CombatProviders>{pod(1)}</CombatProviders>,
    })

  it('is absent while the bank is empty', () => {
    show()
    expect(marks()).toHaveLength(0)
  })

  it('shows the count with its words once the seat has earned an extension, and goes when none is left', () => {
    vi.useFakeTimers()
    const table = show()
    table.update(setBank(1, 2))
    expect(screen.getByRole(role, { name: '2 timeouts left' })).toHaveAttribute('data-bank', '2')
    expect(marks()[0]).not.toHaveAttribute('data-spent')
  })

  it('says "used" for a few seconds after the count drops, then goes quiet again', () => {
    vi.useFakeTimers()
    const table = show()
    table.update(setBank(1, 1))
    table.update(setBank(1, 0))
    const mark = must(marks()[0])
    expect(mark).toHaveAttribute('data-spent', 'true')
    expect(mark).toHaveAccessibleName('Timeout used, 0 timeouts left')
    act(() => vi.advanceTimersByTime(SPENT_MS))
    expect(marks()).toHaveLength(0)
  })

  it('does not mark a seat whose count rose, and leaves the other seats alone', () => {
    vi.useFakeTimers()
    const table = show()
    table.update(setBank(1, 1))
    table.update(setBank(1, 3))
    table.update(setBank(0, 2))
    expect(marks()).toHaveLength(1)
    expect(marks()[0]).not.toHaveAttribute('data-spent')
  })
})

describe('the word beside the count', () => {
  /** The class that hides the word, by the room its pod gives it. */
  const HIDES = { row: null, name: '@max-[36rem]:hidden', none: 'hidden' } as const

  it.each(['row', 'name', 'none'] as const)('gives way with room "%s", the count never', (room) => {
    renderTable({
      state: (state) => ({ ...state, ...setBank(1, 2)(state) }),
      ui: <BankMark seat={1} room={room} />,
    })
    const mark = must(marks()[0])
    const word = must(mark.querySelector<HTMLElement>('[data-words]'))
    expect(word).toHaveTextContent('timeouts left')
    expect(word.className).toBe(HIDES[room] ?? '')
    expect(screen.getByText('2')).not.toHaveAttribute('data-words')
    expect(mark).toHaveAccessibleName('2 timeouts left')
  })
})

describe('what a timeout is', () => {
  it.each(['a press', 'the mouse', 'the keyboard'])('is said at %s', async (by) => {
    const user = userEvent.setup()
    renderTable({
      state: (state) => ({ ...state, ...setBank(1, 2)(state) }),
      ui: <BankMark seat={1} />,
    })
    const mark = screen.getByRole('button', { name: '2 timeouts left' })
    if (by === 'a press') await user.click(mark)
    else if (by === 'the mouse') await user.hover(mark)
    else {
      await user.tab()
      await user.keyboard('{Enter}')
    }
    const words = await screen.findByRole('dialog', { name: '2 timeouts left' })
    for (const line of TIMEOUT_WORDS) expect(words).toHaveTextContent(line)
  })
})
