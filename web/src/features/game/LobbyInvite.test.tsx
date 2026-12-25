// Goal: the lobby tells everybody who may find the game, and hands the host the invite link and the code under the seats, each with a copy button that confirms in words, and the link beside the heading as well; the tab that made the game asks nobody for them, any other tab of the host asks the server and offers Retry when that fails, and a guest neither sees nor asks for them.
import { screen, within } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { saveInvites } from '@/lib/invites'
import { jsonResponse } from '@/test-utils/fakeFetch'
import { MADE_CODE, tokenOf } from '@/test-utils/fakeServer'
import { GAME_ID, renderGame } from '@/test-utils/gameHarness'
import type { ServerScript } from '@/test-utils/fakeServer'
import type { Visibility } from '@/protocol/generated'
import { LOBBY_POLL_MS } from './useGameInfo'

afterEach(() => {
  vi.restoreAllMocks()
  window.sessionStorage.clear()
})

const origin = window.location.origin
const LINK = `${origin}/join/${MADE_CODE}`

/** The lookup of a two-seat game whose second seat is open (an empty name), as a created game looks. */
const info = (visibility: Visibility, names = ['Ana', '']) => ({
  started: false,
  seats: names.map((name, seat) => ({ seat, name })),
  connected: [0],
  ready: [],
  result: null,
  visibility,
})

const remember = (code: string | undefined = MADE_CODE) =>
  saveInvites({
    game: GAME_ID,
    ...(code === undefined ? {} : { code }),
    seats: [{ seat: 0, name: 'Ana', token: tokenOf(0) }],
  })

/** The credentials the page asked for the invites with, one for each time it asked. */
const asked = (h: Awaited<ReturnType<typeof renderGame>>) =>
  h.server.calls
    .filter((call) => call.url.endsWith('/invites'))
    .map((call) => new Headers(call.init?.headers).get('authorization'))

async function hostLobby(visibility: Visibility = 'public', script: ServerScript = {}) {
  const h = await renderGame({ script: { game: () => jsonResponse(200, info(visibility)), ...script } })
  h.join()
  await h.settle()
  return h
}

const invite = () => document.querySelector('[data-slot="join-invite"]') as HTMLElement | null
const visibilityLine = () => document.querySelector('[data-slot="lobby-visibility"]')

describe('who may find the game', () => {
  it.each([
    ['public', 'Listed in the game browser'],
    ['invite', 'Invite only'],
  ] as const)('says a %s game is: %s', async (visibility, words) => {
    await hostLobby(visibility)
    expect(visibilityLine()).toHaveTextContent(words)
    expect(visibilityLine()).toHaveAttribute('data-visibility', visibility)
  })

  it('says nothing about it until the server has said', async () => {
    const h = await renderGame()
    h.join()
    await h.settle()
    expect(visibilityLine()).toBeNull()
  })

  it('is told the same to a guest', async () => {
    const h = await renderGame({
      link: { seat: 1, token: tokenOf(1) },
      script: { game: () => jsonResponse(200, info('public', ['Ana', 'Bo'])) },
    })
    h.join(1)
    await h.settle()
    expect(visibilityLine()).toHaveTextContent('Listed in the game browser')
  })

  it('follows a change the host made, at the next look', async () => {
    let answer: Visibility = 'public'
    const h = await renderGame({ script: { game: () => jsonResponse(200, info(answer)) } })
    h.join()
    await h.settle()
    expect(visibilityLine()).toHaveTextContent('Listed in the game browser')
    answer = 'invite'
    await h.advance(LOBBY_POLL_MS)
    await h.settle()
    expect(visibilityLine()).toHaveTextContent('Invite only')
  })

  it('keeps it, and the invite, across a reload of the page', async () => {
    remember()
    const first = await hostLobby('invite')
    expect(visibilityLine()).toHaveTextContent('Invite only')
    first.unmount()
    await hostLobby('invite')
    expect(visibilityLine()).toHaveTextContent('Invite only')
    expect(within(invite() as HTMLElement).getByRole('link')).toHaveTextContent(LINK)
  })
})

describe('the invite of the host', () => {
  it('shows the link and the code this tab kept', async () => {
    remember()
    await hostLobby()
    const section = within(invite() as HTMLElement)
    expect(section.getByRole('heading', { name: 'Invite players' })).toBeInTheDocument()
    expect(section.getByRole('link')).toHaveAttribute('href', LINK)
    expect(section.getByRole('link')).toHaveTextContent(LINK)
    expect(document.querySelector('[data-slot="invite-code"]')).toHaveTextContent('K7M2-9QXA')
  })

  it('stands under the seats, which keep the first screen beside the deck chooser', async () => {
    remember()
    await hostLobby()
    const seats = document.querySelector('[data-slot="lobby-status"]') as HTMLElement
    expect(
      seats.compareDocumentPosition(invite() as HTMLElement) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy()
  })

  it.each(['Copy invite link', 'Copy link'])('%s copies the link and says so in words', async (name) => {
    remember()
    const h = await hostLobby()
    const copy = screen.getByRole('button', { name })
    expect(copy).toHaveTextContent('Copy')
    await h.user.click(copy)
    expect(await navigator.clipboard.readText()).toBe(LINK)
    expect(copy).toHaveTextContent('Copied')
    expect(copy.nextElementSibling).toHaveTextContent('Copied to the clipboard.')
  })

  it('stands beside the heading in one press, before the seats', async () => {
    remember()
    await hostLobby()
    const copy = screen.getByRole('button', { name: 'Copy invite link' })
    const seats = document.querySelector('[data-slot="lobby-status"]') as HTMLElement
    expect(copy.compareDocumentPosition(seats) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('copies the code the way it is shown, and says so in words', async () => {
    remember()
    const h = await hostLobby()
    const copy = screen.getByRole('button', { name: 'Copy code' })
    await h.user.click(copy)
    expect(await navigator.clipboard.readText()).toBe('K7M2-9QXA')
    expect(copy).toHaveTextContent('Copied')
    expect(within(invite() as HTMLElement).getAllByRole('status')[1]).toHaveTextContent(
      'Copied to the clipboard.',
    )
  })

  it('says it was refused, and to copy by hand, when the browser will not copy', async () => {
    remember()
    const h = await hostLobby()
    // jsdom has no `execCommand`, so the page's fallback fails too.
    vi.spyOn(navigator.clipboard, 'writeText').mockRejectedValue(
      new DOMException('denied', 'NotAllowedError'),
    )
    await h.user.click(screen.getByRole('button', { name: 'Copy code' }))
    expect(screen.getByRole('button', { name: 'Copy code' })).toHaveTextContent('Copy failed')
  })

  it('asks nobody for what this tab already holds', async () => {
    remember()
    const h = await hostLobby()
    expect(asked(h)).toEqual([])
  })

  it('has the link and the code in a tab that never held them, asked for once with the seat of the host', async () => {
    const h = await hostLobby()
    expect(within(invite() as HTMLElement).getByRole('link')).toHaveTextContent(LINK)
    expect(document.querySelector('[data-slot="invite-code"]')).toHaveTextContent('K7M2-9QXA')
    await h.user.click(screen.getByRole('button', { name: 'Copy invite link' }))
    expect(await navigator.clipboard.readText()).toBe(LINK)
    await h.advance(LOBBY_POLL_MS)
    await h.settle()
    expect(asked(h)).toEqual([`Bearer ${tokenOf(0)}`])
  })

  it('lists the seat links the server kept, without the host’s own', async () => {
    await hostLobby('invite', {
      invites: () => jsonResponse(200, { code: null, seats: [{ seat: 1, name: 'Bo', token: tokenOf(1) }] }),
    })
    expect(invite()).toBeNull()
    const links = within(screen.getByRole('list', { name: 'Seat links' }))
    expect(links.getAllByRole('listitem')).toHaveLength(1)
    expect(links.getByRole('listitem')).toHaveTextContent('Bo')
  })

  it('says it could not load them, keeps the lobby working, and has them after Retry', async () => {
    let up = false
    const h = await hostLobby('public', {
      invites: () =>
        up
          ? jsonResponse(200, { code: MADE_CODE, seats: [] })
          : jsonResponse(500, { error: 'internal', message: 'x' }),
    })
    expect(within(invite() as HTMLElement).getByRole('alert')).toHaveTextContent('could not be loaded')
    expect(screen.queryByRole('button', { name: 'Copy invite link' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Ready' })).toBeEnabled()
    up = true
    await h.user.click(within(invite() as HTMLElement).getByRole('button', { name: 'Retry' }))
    await h.settle()
    expect(within(invite() as HTMLElement).getByRole('link')).toHaveTextContent(LINK)
  })

  it('asks the server when the browser will not let the page read its storage', async () => {
    remember()
    vi.spyOn(window, 'sessionStorage', 'get').mockImplementation(() => {
      throw new DOMException('blocked', 'SecurityError')
    })
    await hostLobby()
    expect(within(invite() as HTMLElement).getByRole('link')).toHaveTextContent(LINK)
    expect(screen.getByRole('list', { name: 'Seats' })).toBeInTheDocument()
  })

  it('has no section for a game with a link for every seat, whose links are listed instead', async () => {
    saveInvites({
      game: GAME_ID,
      seats: [
        { seat: 0, name: 'Ana', token: tokenOf(0) },
        { seat: 1, name: 'Bo', token: tokenOf(1) },
      ],
    })
    await hostLobby()
    expect(invite()).toBeNull()
    expect(screen.getByRole('list', { name: 'Seat links' })).toBeInTheDocument()
  })
})

describe('a guest', () => {
  it('sees the seats and the visibility but never the code, even in the tab that holds it', async () => {
    remember()
    const h = await renderGame({
      link: { seat: 1, token: tokenOf(1) },
      script: { game: () => jsonResponse(200, info('invite', ['Ana', 'Bo'])) },
    })
    h.join(1)
    await h.settle()
    expect(asked(h)).toEqual([])
    expect(invite()).toBeNull()
    expect(document.body).not.toHaveTextContent('K7M2-9QXA')
    expect(document.body).not.toHaveTextContent(MADE_CODE)
    expect(screen.queryByRole('link', { name: LINK })).toBeNull()
    expect(visibilityLine()).toHaveTextContent('Invite only')
    expect(within(screen.getByRole('list', { name: 'Seats' })).getAllByRole('listitem')).toHaveLength(2)
  })
})

describe('the seats of a game with an open seat', () => {
  it('shows the open seat as a seat nobody has joined yet, not as a blank name', async () => {
    await hostLobby()
    const rows = within(screen.getByRole('list', { name: 'Seats' })).getAllByRole('listitem')
    expect(rows[0]).toHaveTextContent('Seat 1Anayou')
    expect(rows[1]).toHaveTextContent(/^\D*Seat 2not joined yet/)
    expect(rows[1]).toHaveTextContent('not joined yet')
    expect(rows[1]).toHaveTextContent('Not here')
  })
})
