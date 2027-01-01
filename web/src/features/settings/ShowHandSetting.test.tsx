// Goal: the account's switch "Spectators see my hand" shows what the server has, sends one change, keeps what the server stored, and says so when it could not be read or saved, still showing what holds.
import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import { listCache } from '@/net/listCache'
import type { WatchingApi } from '@/net/watching'
import { renderInRouter } from '@/test-utils/router'
import { ShowHandSetting } from './ShowHandSetting'

beforeEach(() => listCache.clear())

const toggle = () => screen.getByRole('switch', { name: /^Spectators see my hand/ })

async function shown(start: boolean, refuse = false) {
  const sent: boolean[] = []
  const api: WatchingApi = {
    shown: () => Promise.resolve(start),
    show: (on) => {
      sent.push(on)
      return refuse ? Promise.reject(new Error('No.')) : Promise.resolve(on)
    },
  }
  await renderInRouter(<ShowHandSetting api={api} />)
  await waitFor(() => expect(toggle()).not.toHaveAttribute('data-disabled'))
  return sent
}

describe('the account’s switch', () => {
  it.each([true, false])('starts at %s and changes with one press', async (start) => {
    const sent = await shown(start)
    expect(toggle().getAttribute('aria-checked')).toBe(String(start))
    expect(toggle().closest('label')).toHaveTextContent(start ? 'They see your cards' : 'They see card backs')
    await userEvent.click(toggle())
    await waitFor(() => expect(toggle().getAttribute('aria-checked')).toBe(String(!start)))
    expect(sent).toEqual([!start])
  })

  it('goes back when the change is refused', async () => {
    await shown(true, true)
    await userEvent.click(toggle())
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not save this choice. No.')
    expect(toggle().getAttribute('aria-checked')).toBe('true')
  })

  it('says when it cannot be read', async () => {
    const api: WatchingApi = {
      shown: () => Promise.reject(new Error('Gone.')),
      show: () => Promise.resolve(true),
    }
    await renderInRouter(<ShowHandSetting api={api} />)
    expect(await screen.findByRole('alert', {}, { timeout: 5000 })).toHaveTextContent(
      /Could not read this choice/,
    )
  })
})
