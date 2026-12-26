/**
 * The admin's feedback calls (docs/feedback.md): reading the pieces and plans, answering them, closing or vouching for
 * an account's feedback, and what each account's card marks do. A failure is a `FeedbackError`, as for a writer.
 */
import type {
  AccountCardMarks,
  AdminFeedback,
  AdminFeedbackList,
  AdminPlan,
  FeedbackCounts,
  FeedbackKind,
  FeedbackMark,
  FeedbackPage,
  PlanFeedbackBody,
} from '@/protocol/generated'
import { isCount, isFlag, isListOf, isRecord, isText } from './check'
import { createFeedbackCall, isKind, isMaybeText, isState, nothing } from './feedback'
import type { FeedbackOptions } from './feedback'

/** Which pieces to read. */
export interface FeedbackFilter {
  /** The state, or the pieces of closed accounts. */
  state?: 'new' | 'not_now' | 'closed'
  /** The pieces of one plan instead. */
  plan?: string
  kind?: FeedbackKind | null
  page?: FeedbackPage | null
  /** Only pieces older than this one. */
  before?: string | null
}

const isMaybeCount = (value: unknown): boolean => value === null || isCount(value)

const MARKS: Record<FeedbackMark, true> = { link: true, orders: true, posing: true, odd_characters: true }
const isMark = (value: unknown): value is FeedbackMark => isText(value) && Object.hasOwn(MARKS, value)

const isPiece = (value: unknown): value is AdminFeedback =>
  isRecord(value) &&
  isText(value.id) &&
  isText(value.account) &&
  isText(value.username) &&
  isFlag(value.closed) &&
  isFlag(value.friend) &&
  isKind(value.kind) &&
  isText(value.first) &&
  isText(value.second) &&
  isMaybeText(value.page) &&
  isMaybeText(value.version) &&
  isMaybeCount(value.width) &&
  isMaybeCount(value.height) &&
  isMaybeText(value.game) &&
  isMaybeCount(value.turn) &&
  isMaybeText(value.step) &&
  isListOf(value.marks, isMark) &&
  isText(value.created_at) &&
  isState(value.state) &&
  isMaybeText(value.reason)

const isCounts = (value: unknown): value is FeedbackCounts =>
  isRecord(value) &&
  [value.new, value.planned, value.not_now, value.done, value.closed].every((count) => isCount(count))

const readPieces = (body: unknown): AdminFeedbackList | null =>
  isRecord(body) &&
  isListOf(body.items, isPiece) &&
  isFlag(body.more) &&
  isCounts(body.counts) &&
  isText(body.version) &&
  (body.review === 'friends' || body.review === 'public')
    ? {
        items: body.items,
        more: body.more,
        counts: body.counts,
        version: body.version,
        review: body.review,
      }
    : null

const isPlan = (value: unknown): value is AdminPlan =>
  isRecord(value) &&
  isText(value.id) &&
  isText(value.title) &&
  isKind(value.kind) &&
  isMaybeText(value.page) &&
  isMaybeText(value.version) &&
  isCount(value.count) &&
  isMaybeText(value.done_in) &&
  isText(value.created_at)

const readPlans = (body: unknown): AdminPlan[] | null =>
  isRecord(body) && isListOf(body.plans, isPlan) ? body.plans : null

const isMarks = (value: unknown): value is AccountCardMarks =>
  isRecord(value) &&
  isText(value.account) &&
  isText(value.username) &&
  isCount(value.marked) &&
  isCount(value.stopped) &&
  isCount(value.today) &&
  isListOf(value.cards, isText) &&
  isText(value.last_at)

const readMarks = (body: unknown): AccountCardMarks[] | null =>
  isRecord(body) && isListOf(body.accounts, isMarks) ? body.accounts : null

/** The admin's calls; each rejects with a `FeedbackError`. */
export interface AdminFeedbackApi {
  /** A page of pieces, newest first, with the counts over everything. */
  list(filter: FeedbackFilter): Promise<AdminFeedbackList>
  /** Every plan, done ones too, newest first. */
  plans(): Promise<AdminPlan[]>
  /** Plans a piece under a new title or one that exists. */
  plan(id: string, body: PlanFeedbackBody): Promise<void>
  /** Answers a piece with "Not now" and why. */
  notNow(id: string, reason: string): Promise<void>
  /** Makes an answered piece new again. */
  reopen(id: string): Promise<void>
  /** Marks a plan done in a version, or planned again. */
  done(plan: string, version: string | null): Promise<void>
  /** Closes an account's feedback, or opens it again. */
  setClosed(account: string, closed: boolean): Promise<void>
  /** Vouches for an account as a friend, or no longer. */
  setFriend(account: string, friend: boolean): Promise<void>
  /** What each account's card marks do. */
  cardMarks(): Promise<AccountCardMarks[]>
  /** Takes back every card mark of an account. */
  takeBackMarks(account: string): Promise<void>
}

/** Builds the admin's client. */
export function createAdminFeedbackApi(options: FeedbackOptions = {}): AdminFeedbackApi {
  const call = createFeedbackCall(options)
  const at = (path: string, id: string, rest = ''): string =>
    `/api/admin/${path}/${encodeURIComponent(id)}${rest}`
  return {
    list: ({ state = 'new', plan, kind, page, before }) => {
      const query = new URLSearchParams(plan === undefined ? { state } : { plan })
      if (kind) query.set('kind', kind)
      if (page) query.set('page', page)
      if (before) query.set('before', before)
      return call('GET', `/api/admin/feedback?${query.toString()}`, readPieces)
    },
    plans: () => call('GET', '/api/admin/feedback/plans', readPlans),
    plan: async (id, body) => {
      await call('POST', at('feedback', id, '/plan'), nothing, body)
    },
    notNow: async (id, reason) => {
      await call('POST', at('feedback', id, '/not-now'), nothing, { reason })
    },
    reopen: async (id) => {
      await call('POST', at('feedback', id, '/reopen'), nothing)
    },
    done: async (plan, version) => {
      await call('POST', at('feedback/plans', plan, '/done'), nothing, { version })
    },
    setClosed: async (account, closed) => {
      await call(closed ? 'PUT' : 'DELETE', at('feedback/closed', account), nothing)
    },
    setFriend: async (account, friend) => {
      await call(friend ? 'PUT' : 'DELETE', at('feedback/friends', account), nothing)
    },
    cardMarks: () => call('GET', '/api/admin/card-marks', readMarks),
    takeBackMarks: async (account) => {
      await call('DELETE', at('card-marks', account), nothing)
    },
  }
}

/** The admin's client for the page origin. */
export const adminFeedbackApi: AdminFeedbackApi = createAdminFeedbackApi()
