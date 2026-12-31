// Goal: the handlers of a card show its preview on hover (mouse only) and focus and hide it on leaving, pin it on a click that only looks, pin nothing on a click the caller handles (an act: a card played, tapped or chosen), since a pinned preview covers part of the table, the prompt among it, until it is closed, and nothing on the second click of a double press that played it, whichever card lies there by then.
import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { createPreviewStore, PreviewContext } from './preview'
import type { PreviewStore } from './preview'
import { usePreviewHandlers } from './usePreviewHandlers'

function Probe({ act, id = 7 }: { act?: () => void; id?: number }) {
  const handlers = usePreviewHandlers(id, act)
  return (
    <button type="button" {...handlers}>
      a card
    </button>
  )
}

function mount(act?: () => void): { store: PreviewStore; user: ReturnType<typeof userEvent.setup> } {
  const store = createPreviewStore()
  render(
    <PreviewContext value={store}>
      <Probe act={act} />
    </PreviewContext>,
  )
  return { store, user: userEvent.setup() }
}

const card = () => screen.getByRole('button', { name: 'a card' })

describe('a click that only looks', () => {
  it('pins the preview of the card, and a second click takes it away', async () => {
    const { store, user } = mount()
    await user.click(card())
    expect(store.get()).toMatchObject({ id: 7, pinned: true })
    await user.click(card())
    expect(store.get()).toBeNull()
  })

  it('pins on Enter and on Space too', async () => {
    const { store, user } = mount()
    card().focus()
    await user.keyboard('{Enter}')
    expect(store.get()?.pinned).toBe(true)
    await user.keyboard(' ')
    expect(store.get()).toBeNull()
  })
})

describe('a click that acts', () => {
  it('runs the act and pins nothing, however often it is pressed', async () => {
    const act = vi.fn()
    const { store, user } = mount(act)
    await user.click(card())
    await user.click(card())
    expect(act).toHaveBeenCalledTimes(2)
    expect(store.get()?.pinned).not.toBe(true)
  })

  it('does the same from the keyboard', async () => {
    const act = vi.fn()
    const { store, user } = mount(act)
    card().focus()
    await user.keyboard('{Enter} ')
    expect(act).toHaveBeenCalledTimes(2)
    expect(store.get()?.pinned).not.toBe(true)
  })
})

describe('the second click of a double press', () => {
  // The first click casts the card; before the second one the card asks for its modes and has no act left.
  it.each([
    ['at once', 0, undefined],
    ['after a rest', 600, { id: 7, pinned: true }],
  ])('on a card whose act the first one used up, %s', async (_, rest, shown) => {
    const store = createPreviewStore()
    const table = (act?: () => void) => (
      <PreviewContext value={store}>
        <Probe act={act} />
      </PreviewContext>
    )
    const { rerender } = render(table(() => undefined))
    const user = userEvent.setup()
    await user.click(card())
    rerender(table())
    await new Promise((resolve) => setTimeout(resolve, rest))
    await user.click(card())
    if (shown === undefined) expect(store.get()?.pinned).not.toBe(true)
    else expect(store.get()).toMatchObject(shown)
  })
})

describe('the second half of a double press, on the card that closed up into the place of the one just played', () => {
  it.each([
    ['at the same place', 104, 100, null],
    ['of another press far from it', 300, 100, { id: 8, pinned: true }],
  ])('%s', (_, x, y, shown) => {
    const store = createPreviewStore()
    const table = (id: number, act?: () => void) => (
      <PreviewContext value={store}>
        <Probe key={id} id={id} act={act} />
      </PreviewContext>
    )
    const { rerender } = render(table(7, () => undefined))
    fireEvent.click(card(), { clientX: 100, clientY: 100, detail: 1 })
    rerender(table(8))
    fireEvent.click(card(), { clientX: x, clientY: y, detail: 2 })
    if (shown === null) expect(store.get()).toBeNull()
    else expect(store.get()).toMatchObject(shown)
  })
})

describe('hover and focus', () => {
  it('show the preview, unpinned, and leaving hides it', async () => {
    const { store, user } = mount()
    await user.hover(card())
    expect(store.get()).toMatchObject({ id: 7, pinned: false })
    await user.unhover(card())
    expect(store.get()).toBeNull()
    card().focus()
    expect(store.get()).toMatchObject({ id: 7, pinned: false })
    card().blur()
    expect(store.get()).toBeNull()
  })

  it('go on showing a card of a window while it is acted on, until the pointer leaves', async () => {
    const { store, user } = mount(vi.fn())
    await user.click(card())
    expect(store.get()).toMatchObject({ id: 7, pinned: false })
    await user.unhover(card())
    expect(store.get()).toBeNull()
  })

  it.each(['mouse', 'key'])(
    'stop showing a permanent the %s acted on, until it is read again',
    async (by) => {
      const act = vi.fn()
      const { store, user } = mount(act)
      card().parentElement?.setAttribute('data-battlefield-seat', '0')
      if (by === 'mouse') await user.click(card())
      else {
        act.mockClear()
        card().focus()
        expect(store.get()).toMatchObject({ id: 7 })
        await user.keyboard('{Enter}')
      }
      expect(act).toHaveBeenCalledOnce()
      expect(store.get()).toBeNull()
      await user.unhover(card())
      await user.hover(card())
      expect(store.get()).toMatchObject({ id: 7, pinned: false })
    },
  )
})
