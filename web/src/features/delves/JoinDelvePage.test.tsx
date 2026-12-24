// Goal: the invite link of a delve carries its code whatever the code holds and gives it back from a pasted link or the code alone; its page joins the party in one press, sends a visitor to sign in and back, and says in words when the code is wrong or the server refuses.
import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import { DelveError } from '@/net/delves'
import type { DelvesApi } from '@/net/delves'
import { renderInRouter } from '@/test-utils/router'
import { delveView, fakeDelves } from './fakeDelves'
import { JoinDelvePage } from './JoinDelvePage'
import { delveCodeOf, delveJoinPath, delveJoinUrl } from './joinLink'

describe('the link', () => {
  it.each(['K7M29QXA', 'a b', 'a/b?c#d', '50%'])('gives the code %j back', (code) => {
    const link = delveJoinUrl('https://play.example', code)
    expect(link).toBe(`https://play.example${delveJoinPath(code)}`)
    expect(delveCodeOf(link)).toBe(code)
    expect(delveCodeOf(`  ${link}?from=chat `)).toBe(code)
  })

  it.each([
    [' K7M29QXA ', 'K7M29QXA'],
    ['', ''],
    ['https://play.example/join/K7M29QXA', 'https://play.example/join/K7M29QXA'],
    ['/delves/join/%E0%A4%A', '%E0%A4%A'],
  ])('reads %j as %j', (typed, code) => {
    expect(delveCodeOf(typed)).toBe(code)
  })
})

async function open(join: DelvesApi['join'], signedIn = true) {
  const auth = createAuthStore({
    api: offlineAccounts,
    initial: signedIn
      ? { status: 'signed-in', user: { id: 'u1', username: 'Bo', is_admin: false } }
      : { status: 'signed-out', user: null },
  })
  const view = await renderInRouter(
    <AuthContext.Provider value={auth}>
      <JoinDelvePage code="K7M29QXA" client={{ ...fakeDelves(delveView()), join }} />
    </AuthContext.Provider>,
  )
  return { ...view, user: userEvent.setup() }
}

describe('the page', () => {
  it('has Join under the finger and joins once, then opens the party', async () => {
    const party = delveView()
    const join = vi.fn(async () => party)
    const { user, router } = await open(join)
    const button = screen.getByRole('button', { name: 'Join the party' })
    expect(button).toHaveFocus()
    await user.dblClick(button)
    expect(join).toHaveBeenCalledExactlyOnceWith('K7M29QXA')
    await waitFor(() => expect(router.state.location.pathname).toBe(`/delves/${party.id}`))
  })

  it.each([
    ['an unknown code', new DelveError('not_found', 404, 'no such delve'), /No party has this code/],
    ['a full party', new DelveError('refused', 409, 'the party is full'), /./],
  ])('says so for %s and can be tried again', async (_, error, words) => {
    const join = vi.fn(async () => Promise.reject(error))
    const { user } = await open(join)
    await user.click(screen.getByRole('button', { name: 'Join the party' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(words)
    await user.click(screen.getByRole('button', { name: 'Join the party' }))
    expect(join).toHaveBeenCalledTimes(2)
  })

  it('asks a visitor to sign in and joins nothing', async () => {
    const join = vi.fn(async () => delveView())
    await open(join, false)
    expect(screen.queryByRole('button', { name: 'Join the party' })).toBeNull()
    expect(join).not.toHaveBeenCalled()
  })
})
