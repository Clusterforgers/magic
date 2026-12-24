// Goal: the render-loop guard every test runs under catches what blanks a game page with React #185 — a layout effect that sets state on every render, a store selector that builds a new value on every read — and lets ordinary errors and settled components pass.
import { render } from '@testing-library/react'
import { Component, useLayoutEffect, useState } from 'react'
import type { ReactNode } from 'react'
import { describe, expect, it } from 'vitest'
import { create } from 'zustand'
import { guardRenderLoops, isRenderLoop } from './renderLoopGuard'

/** Keeps a thrown render error on the page instead of failing the render call. */
class Catch extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false }
  static getDerivedStateFromError() {
    return { failed: true }
  }
  override render() {
    return this.state.failed ? null : this.props.children
  }
}

function Flipping() {
  const [on, setOn] = useState(false)
  // oxlint-disable-next-line react-hooks/exhaustive-deps -- the loop under test
  useLayoutEffect(() => setOn((was) => !was))
  return <span>{String(on)}</span>
}

function Settling() {
  const [width, setWidth] = useState(0)
  // oxlint-disable-next-line react-hooks/exhaustive-deps -- an effect that settles, under test
  useLayoutEffect(() => setWidth((was) => (was === 120 ? was : 120)))
  return <span>{width}</span>
}

const store = create<{ ids: number[] }>(() => ({ ids: [1, 2] }))

function FreshSelector() {
  const ids = store((state) => state.ids.filter((id) => id > 0))
  return <span>{ids.length}</span>
}

/** The render-loop messages `draw` leads React to log, read from a guard of their own. */
function loopsOf(draw: () => void): string[] {
  const guard = guardRenderLoops({ keep: true })
  try {
    draw()
    return guard.take()
  } finally {
    guard.restore()
  }
}

describe('render-loop guard', () => {
  it.each([
    ['Maximum update depth exceeded. This can happen when…', true],
    ['Minified React error #185; visit https://react.dev/errors/185', true],
    ['The result of getSnapshot should be cached to avoid an infinite loop', true],
    ['Warning: Each child in a list should have a unique "key" prop.', false],
  ])('reads %j as a loop: %s', (message, loop) => {
    expect(isRenderLoop([message])).toBe(loop)
    expect(isRenderLoop([new Error(message)])).toBe(loop)
  })

  it.each([
    ['a layout effect that flips state on every render', () => <Flipping />, true],
    ['a selector that builds a new array on every read', () => <FreshSelector />, true],
    ['a layout effect that compares before it sets', () => <Settling />, false],
  ])('%s', (_, element, loops) => {
    const found = loopsOf(() => render(<Catch>{element()}</Catch>))
    expect(found.length > 0).toBe(loops)
  })
})
