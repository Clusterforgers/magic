// Goal: when the control a keyboard stands on leaves the page, the nearest box that remains holds the focus until it moves on; a control that is shut for a moment, by its own press or behind a window it opened, has the focus back once it is open; a control that takes the focus itself keeps it, a new page starts at its top, a control left before it went changes nothing, and a table looks after its own keys.
import { act, render, screen } from '@testing-library/react'
import { useRef } from 'react'
import { createPortal } from 'react-dom'
import type { ReactNode } from 'react'
import { describe, expect, it } from 'vitest'
import { useFocusKept } from './useFocusKept'

function Shell({
  page = '/a',
  active = true,
  children,
}: {
  page?: string
  active?: boolean
  children: ReactNode
}) {
  const main = useRef<HTMLElement>(null)
  useFocusKept(main, page, active)
  return (
    <main ref={main} tabIndex={-1}>
      {children}
    </main>
  )
}

const failed = (
  <section aria-label="Precons">
    <div role="alert">
      <button type="button">Retry</button>
    </div>
  </section>
)
const loaded = (
  <section aria-label="Precons">
    <ul>
      <li>
        <button type="button">Open</button>
      </li>
    </ul>
  </section>
)

/** Three frames: longer than anything that takes the focus itself. */
const settled = () => act(() => new Promise<void>((done) => setTimeout(done, 60)))

describe('the focus of a control that leaves the page', () => {
  it('stays with the nearest box that remains, which gives it up without a trace', async () => {
    const { rerender } = render(<Shell>{failed}</Shell>)
    screen.getByRole('button', { name: 'Retry' }).focus()
    rerender(<Shell>{loaded}</Shell>)
    await settled()
    const box = screen.getByRole('region', { name: 'Precons' })
    expect(box).toHaveFocus()
    expect(box).toHaveAttribute('data-focus-held')
    screen.getByRole('button', { name: 'Open' }).focus()
    expect(box).not.toHaveAttribute('tabindex')
    expect(box).not.toHaveAttribute('data-focus-held')
  })

  it('goes to the page when no box around it remains, and the page stays focusable', async () => {
    const { rerender } = render(<Shell>{failed}</Shell>)
    screen.getByRole('button', { name: 'Retry' }).focus()
    rerender(<Shell>nothing here</Shell>)
    await settled()
    expect(screen.getByRole('main')).toHaveFocus()
    screen.getByRole('main').blur()
    expect(screen.getByRole('main')).toHaveAttribute('tabindex', '-1')
  })

  it.each([
    [
      'another control took it',
      () => screen.getByRole('button', { name: 'Open' }).focus(),
      '/a',
      true,
      'Open',
    ],
    ['the page is a new one', () => undefined, '/b', true, null],
    ['the page is a table', () => undefined, '/a', false, null],
  ])('is left alone when %s', async (_, after, page, active, holder) => {
    const { rerender } = render(<Shell active={active}>{failed}</Shell>)
    screen.getByRole('button', { name: 'Retry' }).focus()
    rerender(
      <Shell page={page} active={active}>
        {loaded}
      </Shell>,
    )
    after()
    await settled()
    if (holder === null) expect(document.body).toHaveFocus()
    else expect(screen.getByRole('button', { name: holder })).toHaveFocus()
  })

  it('is left alone when the control had lost it before it went', async () => {
    const { rerender } = render(<Shell>{failed}</Shell>)
    screen.getByRole('button', { name: 'Retry' }).focus()
    screen.getByRole('button', { name: 'Retry' }).blur()
    await settled()
    rerender(<Shell>{loaded}</Shell>)
    await settled()
    expect(document.body).toHaveFocus()
  })

  /** A list with one button, shut while its press is under way, and the window it opens beside the page. */
  const picker = (words: string | null, shut: boolean, window: boolean) => (
    <Shell>
      <section aria-label="Party">
        {words === null ? (
          <p>On the way</p>
        ) : (
          <button type="button" disabled={shut}>
            {words}
          </button>
        )}
      </section>
      {window
        ? createPortal(
            <div role="dialog" aria-label="Decks">
              <button type="button">Take</button>
            </div>,
            document.body,
          )
        : null}
    </Shell>
  )

  it.each([
    ['a press that takes a while', false],
    ['a window that closes', true],
  ])('comes back to a control that %s shut', async (_, window) => {
    const { rerender } = render(picker('Choose a deck', false, window))
    screen.getByRole('button', { name: 'Choose a deck' }).focus()
    if (window) screen.getByRole('button', { name: 'Take' }).focus()
    else screen.getByRole('button', { name: 'Choose a deck' }).blur()
    rerender(picker('Choose a deck', true, false))
    await settled()
    expect(screen.getByRole('region', { name: 'Party' })).toHaveFocus()
    rerender(picker('Change deck', false, false))
    await settled()
    expect(screen.getByRole('button', { name: 'Change deck' })).toHaveFocus()
  })

  it('goes to what comes in the place of a control that was shut and left', async () => {
    const { rerender } = render(picker('Descend', false, false))
    screen.getByRole('button', { name: 'Descend' }).focus()
    rerender(picker('Descend', true, false))
    screen.getByRole('button', { name: 'Descend' }).blur()
    await settled()
    rerender(picker(null, false, false))
    await settled()
    expect(screen.getByRole('region', { name: 'Party' })).toHaveFocus()
  })

  it('is left to a window over the page, also while nothing in it has the focus', async () => {
    const { rerender } = render(picker('Choose a deck', false, true))
    screen.getByRole('button', { name: 'Choose a deck' }).focus()
    screen.getByRole('button', { name: 'Take' }).focus()
    screen.getByRole('button', { name: 'Take' }).blur()
    rerender(picker('Choose a deck', true, true))
    await settled()
    expect(document.body).toHaveFocus()
  })

  it('is not taken back by a control the player left before it was shut', async () => {
    const { rerender } = render(picker('Choose a deck', false, false))
    screen.getByRole('button', { name: 'Choose a deck' }).focus()
    screen.getByRole('button', { name: 'Choose a deck' }).blur()
    await settled()
    rerender(picker('Choose a deck', true, false))
    rerender(picker('Choose a deck', false, false))
    await settled()
    expect(document.body).toHaveFocus()
  })
})
