// Goal: a part watched afresh at the same size is not measured again, while a first look, a new part and a changed width or height are, each once for all the parts told together.
import { afterEach, expect, it, vi } from 'vitest'
import { resizeWatch } from './resized'

let tell: (sizes: readonly (readonly [Element, number, number])[]) => void = () => undefined

class Observer {
  constructor(heard: (entries: readonly { target: Element; contentRect: DOMRect }[]) => void) {
    tell = (sizes) =>
      heard(
        sizes.map(([target, width, height]) => ({ target, contentRect: new DOMRect(0, 0, width, height) })),
      )
  }
}

afterEach(() => vi.unstubAllGlobals())

it.each([
  ['the same size again', [20, 10], 0],
  ['another width', [30, 10], 1],
  ['another height', [20, 12], 1],
] as const)('after a first look, %s', (_what, [width, height], more) => {
  vi.stubGlobal('ResizeObserver', Observer)
  const measured = vi.fn()
  resizeWatch(measured)
  const [a, b, late] = [document.createElement('i'), document.createElement('i'), document.createElement('i')]
  tell([
    [a, 20, 10],
    [b, 5, 5],
  ])
  expect(measured).toHaveBeenCalledTimes(1)
  tell([
    [a, width, height],
    [b, 5, 5],
  ])
  expect(measured).toHaveBeenCalledTimes(1 + more)
  tell([[late, 1, 1]])
  expect(measured).toHaveBeenCalledTimes(2 + more)
})

it('is nothing where the browser has no observer', () => {
  vi.stubGlobal('ResizeObserver', undefined)
  expect(resizeWatch(vi.fn())).toBeNull()
})
