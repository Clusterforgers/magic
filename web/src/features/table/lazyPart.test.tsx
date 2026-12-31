/** Goal: a part that loads apart from the table draws nothing until its code is in and then draws in place; once loaded (a preload, or an earlier draw) it draws in the same pass with no gap, and a redraw after loading keeps its state and focus; code that failed to come is asked for again. */
import { act, render, screen } from '@testing-library/react'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { lazyPart, useReady } from './lazyPart'

function Counter({ label }: { label: string }) {
  const [count, setCount] = useState(0)
  return (
    <button type="button" onClick={() => setCount((value) => value + 1)}>
      {label} {count}
    </button>
  )
}

/** A part whose load the test resolves by hand, and how often its code was fetched. */
function gated() {
  let open: (() => void) | null = null
  const gate = new Promise<void>((resolve) => (open = resolve))
  let fetched = 0
  const part = lazyPart(() => {
    fetched += 1
    return gate.then(() => Counter)
  })
  return { part, open: () => open?.(), fetched: () => fetched }
}

describe('a lazily loaded part', () => {
  it.each([
    ['drawn first', false],
    ['preloaded first', true],
  ])(
    '%s: fetches its code once, draws nothing while it loads and then draws in place',
    async (_, preload) => {
      const { part, open, fetched } = gated()
      const loading = preload ? part.load() : null
      render(<part.Part label="Go" />)
      expect(screen.queryByRole('button')).toBeNull()
      await act(async () => {
        open()
        await (loading ?? part.load())
      })
      expect(await screen.findByRole('button', { name: 'Go 0' })).toBeTruthy()
      expect(fetched()).toBe(1)
    },
  )

  it('asks again for code that failed to come once, such as a preload while the connection was gone', async () => {
    let fetched = 0
    const part = lazyPart(() => {
      fetched += 1
      return fetched === 1 ? Promise.reject(new Error('offline')) : Promise.resolve(Counter)
    })
    await expect(part.load()).rejects.toThrow('offline')
    await act(async () => void render(<part.Part label="Go" />))
    expect(await screen.findByRole('button', { name: 'Go 0' })).toBeTruthy()
    expect(fetched).toBe(2)
  })

  it('draws in the same pass once its code is in', async () => {
    const { part, open } = gated()
    open()
    await part.load()
    render(<part.Part label="Now" />)
    expect(screen.getByRole('button', { name: 'Now 0' })).toBeTruthy()
  })

  it('keeps its state and focus across a redraw after it loaded', async () => {
    const { part, open } = gated()
    const view = render(<part.Part label="A" />)
    await act(async () => {
      open()
      await part.load()
    })
    const button = await screen.findByRole('button', { name: 'A 0' })
    act(() => {
      button.click()
      button.focus()
    })
    view.rerender(<part.Part label="B" />)
    const again = screen.getByRole('button', { name: 'B 1' })
    expect(again).toBe(button)
    expect(document.activeElement).toBe(button)
  })

  it.each([
    ['comes', 'in'],
    ['fails', 'in'],
  ])('tells a page that shows something else meanwhile once its load %s', async (end, word) => {
    let settle: () => void = () => undefined
    const part = lazyPart(
      () =>
        new Promise<typeof Counter>((resolve, reject) => {
          settle = () => (end === 'comes' ? resolve(Counter) : reject(new Error('gone')))
        }),
    )
    function Page() {
      return <p>{useReady(part) ? 'in' : 'waiting'}</p>
    }
    render(<Page />)
    expect(screen.getByText('waiting')).toBeInTheDocument()
    await act(async () => settle())
    expect(await screen.findByText(word)).toBeInTheDocument()
    expect(part.ready()).toBe(end === 'comes')
  })
})
