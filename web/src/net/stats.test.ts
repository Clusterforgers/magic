// Goal: the stats client asks the documented addresses with the session cookie, takes every answer the server's own fixture holds, refuses a body it cannot read, and turns every failure into a StatsError with its status; the fixture here is the one the server is tested against.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { WIRE } from '@/features/stats/dev/fixture'
import { fakeFetch, jsonResponse } from '@/test-utils/fakeFetch'
import { createStatsApi, describeStatsError, StatsError } from './stats'
import type { StatsApi } from './stats'

const calls: [string, (api: StatsApi) => Promise<unknown>, unknown, string, string][] = [
  ['the circle', (api) => api.circle(), WIRE.circle, 'GET', '/api/stats/players'],
  [
    'everybody',
    (api) => api.everybody(),
    { circle: WIRE.circle, players: Object.values(WIRE.players) },
    'GET',
    '/api/stats/circle',
  ],
  ['a player', (api) => api.player('a/b'), WIRE.players.ada, 'GET', '/api/stats/players/a%2Fb?games=people'],
  ['bots', (api) => api.player('ada', 'bots'), WIRE.empty, 'GET', '/api/stats/players/ada?games=bots'],
  [
    'two',
    (api) => api.between('ada', 'bela'),
    WIRE.between['ada/bela'],
    'GET',
    '/api/stats/between/ada/bela',
  ],
  ['a game', (api) => api.game('g 1'), WIRE.game, 'GET', '/api/stats/games/g%201'],
  ['the choice', (api) => api.sharing(), WIRE.sharing, 'GET', '/api/stats/sharing'],
  ['a new choice', (api) => api.share(false), { show: false }, 'PUT', '/api/stats/sharing'],
]

describe('requests', () => {
  it.each(calls)('%s', async (_, run, body, method, url) => {
    const fake = fakeFetch(() => jsonResponse(200, body))
    expect(await run(createStatsApi({ fetch: fake.fetch }))).toEqual(body)
    expect(fake.calls.map((call) => [call.url, call.init?.method ?? 'GET', call.init?.credentials])).toEqual([
      [url, method, 'include'],
    ])
  })

  it.each(calls)('%s: a body of another shape is no answer', async (_, run) => {
    for (const body of [null, [], {}, { ...WIRE.circle, players: [{}] }, { show: 'yes' }]) {
      const api = createStatsApi({ fetch: fakeFetch(() => jsonResponse(200, body)).fetch })
      await expect(run(api), JSON.stringify(body)?.slice(0, 40)).rejects.toBeInstanceOf(StatsError)
    }
  })

  it('a guest’s seat speaks with its token, an account with its session alone', async () => {
    const fake = fakeFetch(() => jsonResponse(200, WIRE.game))
    const api = createStatsApi({ fetch: fake.fetch })
    await api.game('g', 'seat-token')
    await api.game('g')
    expect(fake.calls.map((call) => new Headers(call.init?.headers).get('Authorization'))).toEqual([
      'Bearer seat-token',
      null,
    ])
  })

  it('takes every player and pair of the fixture', async () => {
    for (const stats of Object.values(WIRE.players))
      await createStatsApi({ fetch: fakeFetch(() => jsonResponse(200, stats)).fetch }).player(stats.user)
    for (const both of Object.values(WIRE.between))
      await createStatsApi({ fetch: fakeFetch(() => jsonResponse(200, both)).fetch }).between('a', 'b')
  })
})

describe('failures', () => {
  it.each([404, 401, 500])('HTTP %d keeps its status', async (status) => {
    const api = createStatsApi({ fetch: fakeFetch(() => jsonResponse(status, {})).fetch })
    await expect(api.circle()).rejects.toMatchObject({ status })
  })

  it.each([
    [{ error: 'not_counted', message: 'ask again' }, 'not_counted'],
    [{ error: 7 }, null],
    ['gone', null],
  ])('the body %j gives the code %s', async (body, code) => {
    const api = createStatsApi({ fetch: fakeFetch(() => jsonResponse(404, body)).fetch })
    await expect(api.game('g')).rejects.toMatchObject({ status: 404, code })
  })

  it('no answer has the status 0 and says so', async () => {
    const api = createStatsApi({ fetch: () => Promise.reject(new TypeError('down')) })
    const error: unknown = await api.circle().catch((reason: unknown) => reason)
    expect(error).toMatchObject({ status: 0 })
    expect(describeStatsError(error)).toBe('Could not reach the server.')
    expect(describeStatsError(new Error('x'))).toBe('Something went wrong. Try again.')
  })
})

it('reads the same fixture as the server’s tests', () => {
  const server = readFileSync(
    join(import.meta.dirname, '../../../crates/mtg-protocol/tests/fixtures/stats.json'),
    'utf8',
  )
  expect(WIRE).toEqual(JSON.parse(server))
})
