/** Goal: a newer page that waits for something half done says so with a way to take it at once, and says nothing while none waits. */
import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { comeThrough, holdPage } from '@/lib/newPage'
import { NewPageNote } from './NewPageNote'

afterEach(() => vi.unstubAllGlobals())

it('stands while the new page waits, loads it on demand, and goes with the reason', async () => {
  const reload = vi.fn<() => void>()
  document.body.insertAdjacentHTML('beforeend', '<script type="module" src="/assets/index-old.js"></script>')
  vi.stubGlobal('fetch', () =>
    Promise.resolve(new Response('<script type="module" src="/assets/index-new.js"></script>')),
  )
  const release = holdPage(() => true)
  render(<NewPageNote reload={reload} />)
  expect(screen.queryByRole('status')).toBeNull()
  void comeThrough(() => Promise.reject(new Error('404')), vi.fn<() => void>())
  expect(await screen.findByRole('status')).toHaveTextContent('A new version is out')
  await userEvent.click(screen.getByRole('button', { name: 'Load now' }))
  expect(reload).toHaveBeenCalledTimes(1)
  await act(async () => {
    release()
    await new Promise((resolve) => setTimeout(resolve, 700))
  })
  expect(screen.queryByRole('status')).toBeNull()
})
