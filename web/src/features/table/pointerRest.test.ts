// Goal: a card that comes under a mouse at rest after a press (a box closed over it) waits for a real move, as does one that opens under a finger's tap, a card the mouse moves onto answers at once, and a finger's press is known until a key or the mouse follows it.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { onceMoved, pressedByFinger } from './pointerRest'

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
    ['where a finger pressed', [100, 100], [100, 100], 'touch', false],
    ['far from where a finger pressed', [100, 100], [160, 100], 'touch', true],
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

describe('a press by a finger', () => {
  it.each([
    ['is the last one', [at('pointerdown', 5, 5, 'touch')], true],
    ['ends with the mouse', [at('pointerdown', 5, 5, 'touch'), at('pointerdown', 5, 5)], false],
    [
      'ends with a key',
      [at('pointerdown', 5, 5, 'touch'), new KeyboardEvent('keydown', { key: 'Tab' })],
      false,
    ],
  ])('%s', (_what, events, by) => {
    for (const event of events) document.dispatchEvent(event)
    expect(pressedByFinger()).toBe(by)
  })
})
