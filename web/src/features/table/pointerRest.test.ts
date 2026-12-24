// Goal: a card that comes under a mouse at rest after a press (a box closed over it) waits for a real move, a card the mouse moves onto answers at once, and a finger's press is known until a key or the mouse follows it.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { focusQuietly, focusReads, onceMoved } from './pointerRest'

const at = (type: string, x: number, y: number, pointerType = 'mouse'): PointerEvent =>
  Object.assign(new MouseEvent(type, { bubbles: true, clientX: x, clientY: y }), {
    pointerType,
  }) as PointerEvent

function card(): HTMLElement {
  const element = document.createElement('button')
  document.body.append(element)
  return element
}

afterEach(() => document.body.replaceChildren())

describe('a pointer that enters a card', () => {
  it.each([
    ['far from the press', [100, 100], [160, 100], 'mouse', true],
    ['a few pixels on', [100, 100], [104, 100], 'mouse', true],
    ['at the press', [100, 100], [100, 100], 'mouse', false],
    ['a pixel off the press', [100, 100], [101, 101], 'mouse', false],
    ['after a finger', [100, 100], [100, 100], 'touch', true],
  ] as const)('%s', (_what, down, enter, kind, at_once) => {
    const element = card()
    const then = vi.fn()
    document.body.dispatchEvent(at('pointerdown', down[0], down[1], kind))
    onceMoved(element, at('pointerenter', enter[0], enter[1]), then)
    expect(then).toHaveBeenCalledTimes(at_once ? 1 : 0)
  })

  it.each([
    [
      'a real move on the card shows it',
      (one: HTMLElement) => one.dispatchEvent(at('pointermove', 110, 100)),
      1,
    ],
    ['a tremble does not', (one: HTMLElement) => one.dispatchEvent(at('pointermove', 102, 100)), 0],
    [
      'a move that lands elsewhere does not',
      () => document.body.dispatchEvent(at('pointermove', 300, 100)),
      0,
    ],
    [
      'nor one after it left',
      (one: HTMLElement) => {
        one.dispatchEvent(at('pointerleave', 130, 100))
        one.dispatchEvent(at('pointermove', 110, 100))
      },
      0,
    ],
  ])('%s', (_what, act, times) => {
    const element = card()
    const then = vi.fn()
    document.body.dispatchEvent(at('pointerdown', 100, 100))
    onceMoved(element, at('pointerenter', 100, 100), then)
    act(element)
    expect(then).toHaveBeenCalledTimes(times)
  })
})

describe('the focus reads a card', () => {
  const key = () => new KeyboardEvent('keydown', { key: 'Tab' })
  const moved = (move: (element: HTMLElement) => void): boolean => {
    const element = document.body.appendChild(document.createElement('button'))
    let reads = false
    element.addEventListener('focus', () => (reads = focusReads()))
    move(element)
    expect(document.activeElement).toBe(element)
    element.remove()
    return reads
  }

  it.each([
    ['not after a finger', () => [at('pointerdown', 5, 5, 'touch')], false],
    ['after the mouse', () => [at('pointerdown', 5, 5, 'touch'), at('pointerdown', 5, 5)], true],
    ['after a key', () => [at('pointerdown', 5, 5, 'touch'), key()], true],
  ])('%s', (_what, events, by) => {
    for (const event of events()) document.dispatchEvent(event)
    expect(moved((element) => element.focus())).toBe(by)
  })

  it('never where the program moves it, and again once a key does', () => {
    document.dispatchEvent(key())
    expect(moved(focusQuietly)).toBe(false)
    expect(moved((element) => element.focus())).toBe(true)
  })
})
