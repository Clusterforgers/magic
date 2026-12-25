// Goal: a press that ends a look at a card reaches nothing, by mouse or finger: neither the press nor its click, right click or drag; the next press is whole again, a late click falls away only for a moment, and a hold leaves its own press alone.
import { fireEvent } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { forgetSwallowed, swallowEnd, swallowPress } from './swallow'

const HEARD = [
  'pointerdown',
  'mousedown',
  'mousemove',
  'mouseup',
  'click',
  'contextmenu',
  'dblclick',
] as const
let heard: string[] = []
let button: HTMLButtonElement

beforeEach(() => {
  vi.useFakeTimers()
  heard = []
  button = document.createElement('button')
  for (const name of HEARD) button.addEventListener(name, () => heard.push(name))
  document.body.append(button)
})
afterEach(() => {
  forgetSwallowed()
  button.remove()
  vi.useRealTimers()
})

/** Swallows the next press as the reader of a card does. */
function closeOnPress(): void {
  window.addEventListener('pointerdown', swallowPress, { capture: true, once: true })
}

describe('swallowPress', () => {
  it.each([
    ['a click', ['mouseDown', 'pointerUp', 'mouseUp', 'click']],
    ['a right click', ['mouseDown', 'contextMenu', 'pointerUp', 'mouseUp']],
    ['a drag', ['mouseDown', 'mouseMove', 'mouseMove', 'pointerUp', 'mouseUp']],
    ['a double click', ['mouseDown', 'pointerUp', 'mouseUp', 'click', 'doubleClick']],
  ] as const)('keeps %s from the control under it', (_, events) => {
    closeOnPress()
    fireEvent.pointerDown(button)
    for (const name of events) fireEvent[name](button)
    expect(heard).toEqual([])
  })

  it('lets the next press through whole', () => {
    closeOnPress()
    fireEvent.pointerDown(button)
    fireEvent.pointerUp(button)
    fireEvent.click(button)
    fireEvent.pointerDown(button)
    fireEvent.mouseDown(button)
    fireEvent.pointerUp(button)
    fireEvent.click(button)
    expect(heard).toEqual(['pointerdown', 'mousedown', 'click'])
  })

  it('forgets the press soon after it is let go, so a click by key or script works', () => {
    closeOnPress()
    fireEvent.pointerDown(button)
    fireEvent.pointerUp(button)
    vi.advanceTimersByTime(1000)
    fireEvent.click(button)
    expect(heard).toEqual(['click'])
  })
})

describe('swallowEnd', () => {
  it.each([
    ['mouse', true, ['mouseup']],
    ['finger', false, ['mousemove', 'mouseup']],
  ] as const)('a held %s neither clicks nor drags', (_, mouse, want) => {
    swallowEnd(mouse)
    fireEvent.mouseMove(button)
    fireEvent.pointerUp(button)
    fireEvent.mouseUp(button)
    fireEvent.click(button)
    fireEvent.contextMenu(button)
    expect(heard).toEqual(want)
  })
})
