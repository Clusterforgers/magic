// Goal: the client of the account's "Spectators see my hand" asks and tells the one address with the session cookie, returns what the server stored, and turns a refusal, an answer it cannot read and a server it cannot reach into an error with words.
import { describe, expect, it } from 'vitest'
import { fakeFetch, jsonResponse } from '@/test-utils/fakeFetch'
import { createWatchingApi } from './watching'

describe('the account’s switch', () => {
  it.each([true, false])('reads and stores %s', async (on) => {
    const fake = fakeFetch(() => jsonResponse(200, { show_hand: on }))
    const api = createWatchingApi({ fetch: fake.fetch })
    expect(await api.shown()).toBe(on)
    expect(await api.show(on)).toBe(on)
    expect(
      fake.calls.map(({ url, init }) => [url, init?.method ?? 'GET', init?.credentials, init?.body]),
    ).toEqual([
      ['/api/me/watching', 'GET', 'include', undefined],
      ['/api/me/watching', 'PUT', 'include', JSON.stringify({ show_hand: on })],
    ])
  })

  it.each([
    ['a refusal', () => jsonResponse(401, { error: 'signed_out' }), /HTTP 401/],
    ['no switch', () => jsonResponse(200, {}), /cannot read/],
    ['another type', () => jsonResponse(200, { show_hand: 'yes' }), /cannot read/],
  ])('%s is an error', async (_, answer, words) => {
    const api = createWatchingApi({ fetch: fakeFetch(answer).fetch })
    await expect(api.shown()).rejects.toThrow(words)
    await expect(api.show(false)).rejects.toThrow(words)
  })

  it('says so when nobody answers', async () => {
    const api = createWatchingApi({ fetch: () => Promise.reject(new TypeError('offline')) })
    await expect(api.shown()).rejects.toThrow('Could not reach the server.')
  })
})
