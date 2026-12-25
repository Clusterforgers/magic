// Goal: a hovered card is read on by R, a held mouse, a right click or the wheel, and none of them plays or chooses it; while it is read the table hears no key, and Escape, R, Enter or a press outside close it and do nothing else.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { HOLD_MS } from '@/lib/cardHold'
import { forgetSwallowed } from '@/lib/swallow'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { READS_KEY, READS_KNOWN } from './holdTip'

const preview = () => screen.queryByTestId('card-preview')
const pinned = () => preview()?.hasAttribute('data-pinned') === true
const card = (root: HTMLElement) =>
  must(root.querySelector<HTMLElement>('[data-battlefield-seat="1"] button[data-object-id]'))

beforeEach(() => window.localStorage.clear())
afterEach(() => {
  forgetSwallowed()
  vi.useRealTimers()
})

/** A mouse held on `target` for longer than a hold, then let go with its click. */
function holdMouse(target: HTMLElement): void {
  vi.useFakeTimers()
  const at = { pointerType: 'mouse', button: 0, buttons: 1, isPrimary: true, clientX: 5, clientY: 5 }
  fireEvent.pointerDown(target, at)
  act(() => void vi.advanceTimersByTime(HOLD_MS + 20))
  fireEvent.pointerUp(target, at)
  fireEvent.click(target, at)
}

describe('reading a hovered card', () => {
  it.each([
    ['R', () => fireEvent.keyDown(document.body, { key: 'r' })],
    ['a held mouse', holdMouse],
    [
      'a right click',
      (target: HTMLElement) => fireEvent.contextMenu(target, { button: 2, clientX: 9, clientY: 9 }),
    ],
  ] as const)('%s pins it', async (_, press) => {
    const { user, container } = renderTable({ seats: 2 })
    await user.hover(card(container))
    expect(pinned()).toBe(false)
    press(card(container))
    expect(pinned()).toBe(true)
  })

  it('leaves the letter R to a field', async () => {
    const { user, container } = renderTable({ seats: 2 })
    await user.hover(card(container))
    const field = document.createElement('input')
    document.body.append(field)
    fireEvent.keyDown(field, { key: 'r' })
    expect(pinned()).toBe(false)
    field.remove()
  })

  it('scrolls its text with the wheel over the card', async () => {
    const { user, container } = renderTable({ seats: 2 })
    await user.hover(card(container))
    const panel = must(preview())
    Object.defineProperty(panel, 'scrollHeight', { value: 900 })
    Object.defineProperty(panel, 'clientHeight', { value: 500 })
    fireEvent.wheel(card(container), { deltaY: 120 })
    expect(panel.scrollTop).toBe(120)
    expect(pinned()).toBe(false)
  })
})

describe('a card being read', () => {
  async function reading() {
    const app = renderTable({ seats: 2 })
    await app.user.hover(card(app.container))
    fireEvent.keyDown(document.body, { key: 'r' })
    expect(pinned()).toBe(true)
    return app
  }

  it.each(['Escape', 'Enter', 'r', 'R'])('closes on %s, which the table does not hear', async (key) => {
    await reading()
    const heard = vi.fn()
    document.addEventListener('keydown', heard)
    fireEvent.keyDown(must(preview()), { key })
    expect(preview()).toBeNull()
    expect(heard).not.toHaveBeenCalled()
    document.removeEventListener('keydown', heard)
  })

  it.each([' ', 'a', '1', 'ArrowDown', 'z'])('keeps the key "%s" from the table', async (key) => {
    await reading()
    const heard = vi.fn()
    document.addEventListener('keydown', heard)
    fireEvent.keyDown(must(preview()), { key })
    expect(pinned()).toBe(true)
    expect(heard).not.toHaveBeenCalled()
    document.removeEventListener('keydown', heard)
  })

  it.each([
    ['m', 0],
    ['k', 0],
    ['1', 0],
    ['Enter', 1],
  ])('with a button of the card focused, "%s" is heard behind it %i times', async (key, times) => {
    await reading()
    const heard = vi.fn()
    document.addEventListener('keydown', heard)
    const button = must(must(preview()).querySelector('button'))
    button.focus()
    fireEvent.keyDown(button, { key })
    expect(heard).toHaveBeenCalledTimes(times)
    document.removeEventListener('keydown', heard)
  })

  it('closes on a press on a control, which stays unpressed', async () => {
    const { user } = await reading()
    const clicked = vi.fn()
    const control = document.createElement('button')
    control.addEventListener('click', clicked)
    document.body.append(control)
    await user.click(control)
    expect(preview()).toBeNull()
    expect(clicked).not.toHaveBeenCalled()
    await user.click(control)
    expect(clicked).toHaveBeenCalledTimes(1)
    control.remove()
  })

  it('counts the cards read, up to the number after which the panel says no more how', async () => {
    const { user, container } = renderTable({ seats: 2 })
    for (let read = 0; read < READS_KNOWN + 2; read += 1) {
      await user.hover(card(container))
      fireEvent.keyDown(document.body, { key: 'r' })
      fireEvent.keyDown(must(preview()), { key: 'Escape' })
      await user.unhover(card(container))
    }
    expect(window.localStorage.getItem(READS_KEY)).toBe(String(READS_KNOWN))
  })
})
