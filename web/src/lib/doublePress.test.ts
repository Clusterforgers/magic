// Goal: the second and later presses of a quick row start no selection of words where none that can be selected lie under them (a control, the ground beside one that has just gone), and are left alone on words, in a field, and once the page let go; a first press is never touched.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { keepWordsUnselected } from './doublePress'

const PAGE = `
  <div id="dock"><button style="user-select: none">Pass</button></div>
  <p>Words of the log</p><input value="field">`

let release: () => void = () => undefined
afterEach(() => {
  release()
  Reflect.deleteProperty(document, 'caretPositionFromPoint')
})

/** Presses `selector` where the browser finds the text of `nearest`, whose box is or is not under the point. */
function kept(selector: string, nearest: string, over: boolean, detail: number): boolean {
  const words = document.querySelector(nearest)
  vi.spyOn(words as Element, 'getBoundingClientRect').mockReturnValue(
    over ? new DOMRect(0, 0, 100, 20) : new DOMRect(500, 0, 100, 20),
  )
  Object.assign(document, { caretPositionFromPoint: () => ({ offsetNode: words?.firstChild, offset: 0 }) })
  const at = { clientX: 10, clientY: 10, detail, bubbles: true, cancelable: true }
  const event = new MouseEvent('mousedown', at)
  document.querySelector(selector)?.dispatchEvent(event)
  return event.defaultPrevented
}

describe('a quick row of presses', () => {
  it.each([
    ['a control', 'button', 'button', true, true],
    ['the ground beside a control, the log being the nearest text', '#dock', 'p', false, true],
    ['words', 'p', 'p', true, false],
    ['a field', 'input', 'p', false, false],
  ])('on %s', (_, selector, nearest, over, held) => {
    document.body.innerHTML = PAGE
    release = keepWordsUnselected(document)
    expect([1, 2, 3].map((detail) => kept(selector, nearest, over, detail))).toEqual([false, held, held])
    release()
    expect(kept(selector, nearest, over, 2)).toBe(false)
  })
})
