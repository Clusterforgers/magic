// Goal: a page that throws while drawing shows a calm message with a Reload button instead of going blank.
import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { CrashBoundary, CrashScreen } from './CrashScreen'

function Broken(): never {
  throw new Error('boom')
}

describe('CrashScreen', () => {
  it('replaces a tree that throws', () => {
    const quiet = vi.spyOn(console, 'error').mockImplementation(() => undefined)
    render(
      <CrashBoundary>
        <Broken />
      </CrashBoundary>,
    )
    quiet.mockRestore()
    expect(screen.getByRole('alert')).toHaveTextContent('This page hit a snag')
    expect(screen.getByRole('button', { name: 'Reload' })).toBeInTheDocument()
  })

  it('reloads on the button', () => {
    const reload = vi.fn()
    render(<CrashScreen reload={reload} />)
    fireEvent.click(screen.getByRole('button', { name: 'Reload' }))
    expect(reload).toHaveBeenCalledOnce()
  })

  it('leaves a healthy tree alone', () => {
    render(
      <CrashBoundary>
        <p>fine</p>
      </CrashBoundary>,
    )
    expect(screen.getByText('fine')).toBeInTheDocument()
  })
})
