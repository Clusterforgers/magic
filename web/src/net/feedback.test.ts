// Goal: both feedback clients send each call to its endpoint with the session cookie and the right body, hand on only answers that match the generated types, and turn every failure into a FeedbackError with the server's code or a local one, each with words of its own for the writer.
import { describe, expect, it } from 'vitest'
import { describeFeedbackError } from '@/features/feedback/words'
import type { FeedbackBody } from '@/protocol/generated'
import { fakeFetch, jsonResponse } from '@/test-utils/fakeFetch'
import { createAdminFeedbackApi } from './adminFeedback'
import { createFeedbackApi, FEEDBACK_ERROR_CODES, FeedbackError } from './feedback'

const none = () => new Response(null, { status: 204 })
const writer = (answer: () => Response | Promise<Response>) => {
  const fake = fakeFetch(answer)
  return { api: createFeedbackApi({ fetch: fake.fetch }), calls: fake.calls }
}
const admin = (answer: () => Response | Promise<Response>) => {
  const fake = fakeFetch(answer)
  return { api: createAdminFeedbackApi({ fetch: fake.fetch }), calls: fake.calls }
}
const sent = (calls: ReturnType<typeof fakeFetch>['calls']) =>
  calls.map((call) => [call.init?.method, call.url, call.init?.body ?? null])

const BODY: FeedbackBody = {
  kind: 'hard',
  first: 'Undo a land',
  second: '',
  context: { page: 'table', version: true, width: 390, height: 844, game: null, turn: 5, step: 'Main1' },
}
const MINE = {
  id: 'f1',
  me_too: false,
  kind: 'hard',
  first: 'Undo a land',
  second: '',
  created_at: '2026-12-24T10:00:00Z',
  state: 'new',
  title: null,
  reason: null,
  done_in: null,
}
const PIECE = {
  ...MINE,
  account: 'a1',
  username: 'ada',
  closed: false,
  friend: true,
  page: null,
  version: null,
  width: null,
  height: null,
  game: null,
  turn: null,
  step: null,
  marks: ['link'],
}
const COUNTS = { new: 1, planned: 0, not_now: 0, done: 0, closed: 0 }
const LIST = { items: [PIECE], more: false, counts: COUNTS, version: 'v2', review: 'friends' }

describe('the calls', () => {
  it('of a writer', async () => {
    const { api, calls } = writer(none)
    await api.send(BODY)
    await api.takeBack('f/1')
    await api.meToo('p1', true)
    await api.meToo('p1', false)
    expect(sent(calls)).toEqual([
      ['POST', '/api/feedback', JSON.stringify(BODY)],
      ['DELETE', '/api/feedback/f%2F1', null],
      ['PUT', '/api/feedback/planned/p1/me-too', null],
      ['DELETE', '/api/feedback/planned/p1/me-too', null],
    ])
    expect(calls.every((call) => call.init?.credentials === 'include')).toBe(true)
  })

  it('of an admin', async () => {
    const { api, calls } = admin(none)
    await api.plan('f1', { to: 'existing', plan: 'p1' })
    await api.notNow('f1', 'later')
    await api.reopen('f1')
    await api.done('p1', 'v2')
    await api.done('p1', null)
    await api.setClosed('a1', true)
    await api.setClosed('a1', false)
    await api.setFriend('a1', true)
    await api.setFriend('a1', false)
    await api.takeBackMarks('a1')
    expect(sent(calls)).toEqual([
      ['POST', '/api/admin/feedback/f1/plan', '{"to":"existing","plan":"p1"}'],
      ['POST', '/api/admin/feedback/f1/not-now', '{"reason":"later"}'],
      ['POST', '/api/admin/feedback/f1/reopen', null],
      ['POST', '/api/admin/feedback/plans/p1/done', '{"version":"v2"}'],
      ['POST', '/api/admin/feedback/plans/p1/done', '{"version":null}'],
      ['PUT', '/api/admin/feedback/closed/a1', null],
      ['DELETE', '/api/admin/feedback/closed/a1', null],
      ['PUT', '/api/admin/feedback/friends/a1', null],
      ['DELETE', '/api/admin/feedback/friends/a1', null],
      ['DELETE', '/api/admin/card-marks/a1', null],
    ])
  })

  it('name the filter only where there is one', async () => {
    const { api, calls } = admin(() => jsonResponse(200, LIST))
    await api.list({})
    await api.list({ state: 'closed', kind: 'idea', page: 'decks', before: 'f9' })
    await api.list({ plan: 'p1' })
    expect(calls.map((call) => call.url)).toEqual([
      '/api/admin/feedback?state=new',
      '/api/admin/feedback?state=closed&kind=idea&page=decks&before=f9',
      '/api/admin/feedback?plan=p1',
    ])
  })
})

describe('the answers', () => {
  it('are handed on when they match', async () => {
    const mine = { items: [MINE], left_today: 4, closed: false }
    expect(await writer(() => jsonResponse(200, mine)).api.mine()).toEqual(mine)
    expect(await admin(() => jsonResponse(200, LIST)).api.list({})).toEqual(LIST)
  })

  it.each([
    ['no object', []],
    ['no items', { left_today: 1, closed: false }],
    ['an unknown state', { items: [{ ...MINE, state: 'eaten' }], left_today: 1, closed: false }],
    ['an unknown kind', { items: [{ ...MINE, kind: '__proto__' }], left_today: 1, closed: false }],
  ])('are refused with %s', async (_what, body) => {
    await expect(writer(() => jsonResponse(200, body)).api.mine()).rejects.toMatchObject({
      code: 'bad_response',
    })
  })

  it('of an admin are refused with a mark or a review nobody knows', async () => {
    for (const body of [
      { ...LIST, items: [{ ...PIECE, marks: ['fine'] }] },
      { ...LIST, review: 'nobody' },
    ])
      await expect(admin(() => jsonResponse(200, body)).api.list({})).rejects.toMatchObject({
        code: 'bad_response',
      })
  })
})

describe('a failure', () => {
  it.each(FEEDBACK_ERROR_CODES)('%s keeps its code', async (code) => {
    const { api } = writer(() => jsonResponse(400, { error: code, message: 'server words' }))
    const error = await api.send(BODY).catch((reason: unknown) => reason)
    expect(error).toMatchObject({ code, status: 400 })
    expect(describeFeedbackError(error)).not.toContain('server words')
  })

  it('without an answer or a readable one is told apart', async () => {
    await expect(writer(() => Promise.reject(new Error('down'))).api.mine()).rejects.toMatchObject({
      code: 'network',
    })
    await expect(writer(() => new Response('<html>', { status: 502 })).api.mine()).rejects.toMatchObject({
      code: 'bad_response',
    })
    await expect(
      writer(() => jsonResponse(400, { error: 'toString', message: 'x' })).api.mine(),
    ).rejects.toMatchObject({ code: 'unknown' })
  })

  it('that the writer can do something about has words of its own', () => {
    const own = [
      'holds_key',
      'feedback_closed',
      'day_limit',
      'open_limit',
      'box_full',
      'unauthenticated',
    ] as const
    const words = own.map((code) => describeFeedbackError(new FeedbackError(code, 400, '')))
    expect(new Set(words).size).toBe(own.length)
  })
})
