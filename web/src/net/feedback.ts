/**
 * The feedback endpoints of `mtg-server` a writer uses (docs/feedback.md): the own list, sending a piece, taking one
 * back, the planned titles and "Me too". The bodies are the generated types of `mtg_protocol::rest`; every answer is
 * checked at runtime and every failure is a `FeedbackError` with a stable code.
 */
import type {
  FeedbackBody,
  FeedbackErrorCode,
  FeedbackKind,
  FeedbackState,
  MyFeedback,
  MyFeedbackList,
  PlannedFeedback,
  PlannedFeedbackList,
} from '@/protocol/generated'
import type { Fetch } from './api'
import { isCount, isFlag, isListOf, isRecord, isText } from './check'

// A `Record` over every code, so a code added in Rust (and so to the generated union) stops this file compiling.
const CODES: Record<FeedbackErrorCode, true> = {
  invalid_request: true,
  blank: true,
  too_long: true,
  holds_key: true,
  copied_words: true,
  unauthenticated: true,
  forbidden: true,
  forbidden_origin: true,
  feedback_closed: true,
  not_found: true,
  answered: true,
  admin_account: true,
  payload_too_large: true,
  unsupported_media_type: true,
  day_limit: true,
  open_limit: true,
  box_full: true,
  rate_limited: true,
  accounts_unavailable: true,
  unavailable: true,
  internal: true,
}

const isCode = (value: string): value is FeedbackErrorCode => Object.hasOwn(CODES, value)

/** Every `error` code the feedback endpoints send. */
export const FEEDBACK_ERROR_CODES: readonly FeedbackErrorCode[] = Object.keys(CODES).filter(isCode)

/** The codes of a `FeedbackError`: the server's, plus `unknown`, `network` and `bad_response` raised locally. */
export type FeedbackFailureCode = FeedbackErrorCode | 'unknown' | 'network' | 'bad_response'

/** A failed feedback call; show `describeFeedbackError`, not its message. */
export class FeedbackError extends Error {
  /** What went wrong, for code to act on. */
  readonly code: FeedbackFailureCode
  /** The HTTP status, or 0 when no answer arrived. */
  readonly status: number

  constructor(code: FeedbackFailureCode, status: number, message: string) {
    super(message)
    this.name = 'FeedbackError'
    this.code = code
    this.status = status
  }
}

/** Options for the feedback clients. */
export interface FeedbackOptions {
  /** Defaults to the global `fetch`, looked up at call time. */
  fetch?: Fetch
  /** Prefix for every path; empty means the page origin. */
  baseUrl?: string
}

/** Sends one request and reads its answer; `read` gives `null` for an answer it cannot use. */
export type FeedbackCall = <T>(
  method: 'GET' | 'POST' | 'PUT' | 'DELETE',
  path: string,
  read: (body: unknown) => T | null,
  body?: unknown,
) => Promise<T>

/** Reads an answer that carries nothing. */
export const nothing = (): true => true

function parseJson(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

/** The one way both feedback clients talk to the server. */
export function createFeedbackCall(options: FeedbackOptions = {}): FeedbackCall {
  const base = options.baseUrl ?? ''
  return async (method, path, read, body) => {
    const send: Fetch = options.fetch ?? ((url, request) => globalThis.fetch(url, request))
    let response: Response
    let answer: unknown
    try {
      response = await send(`${base}${path}`, {
        credentials: 'include',
        method,
        ...(body === undefined
          ? {}
          : { headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }),
      })
      answer = parseJson(await response.text())
    } catch {
      throw new FeedbackError('network', 0, 'Could not reach the server.')
    }
    if (!response.ok) {
      if (isRecord(answer) && isText(answer.error) && isText(answer.message)) {
        const code = isCode(answer.error) ? answer.error : 'unknown'
        throw new FeedbackError(code, response.status, answer.message)
      }
      throw new FeedbackError('bad_response', response.status, `HTTP ${response.status}`)
    }
    const value = read(answer)
    if (value === null) throw new FeedbackError('bad_response', response.status, 'An unreadable answer.')
    return value
  }
}

const KINDS: Record<FeedbackKind, true> = { wrong: true, hard: true, idea: true }
const STATES: Record<FeedbackState, true> = { new: true, planned: true, not_now: true, done: true }

/** Whether a value read off the wire is a kind of feedback. */
export const isKind = (value: unknown): value is FeedbackKind => isText(value) && Object.hasOwn(KINDS, value)
/** Whether a value read off the wire is a state of feedback. */
export const isState = (value: unknown): value is FeedbackState =>
  isText(value) && Object.hasOwn(STATES, value)
/** Whether a value read off the wire is a text or absent. */
export const isMaybeText = (value: unknown): value is string | null => value === null || isText(value)

const isMine = (value: unknown): value is MyFeedback =>
  isRecord(value) &&
  isText(value.id) &&
  isFlag(value.me_too) &&
  isKind(value.kind) &&
  isText(value.first) &&
  isText(value.second) &&
  isText(value.created_at) &&
  isState(value.state) &&
  isMaybeText(value.title) &&
  isMaybeText(value.reason) &&
  isMaybeText(value.done_in)

const readMine = (body: unknown): MyFeedbackList | null =>
  isRecord(body) && isListOf(body.items, isMine) && isCount(body.left_today) && isFlag(body.closed)
    ? { items: body.items, left_today: body.left_today, closed: body.closed }
    : null

const isPlanned = (value: unknown): value is PlannedFeedback =>
  isRecord(value) && isText(value.id) && isText(value.title) && isKind(value.kind) && isFlag(value.mine)

const readPlanned = (body: unknown): PlannedFeedback[] | null =>
  isRecord(body) && isListOf(body.planned, isPlanned) ? (body as PlannedFeedbackList).planned : null

/** A writer's calls; each rejects with a `FeedbackError`. */
export interface FeedbackApi {
  /** The account's own pieces and what became of them, newest first. */
  mine(): Promise<MyFeedbackList>
  /** Sends a piece. */
  send(body: FeedbackBody): Promise<void>
  /** Takes the account's own piece back. */
  takeBack(id: string): Promise<void>
  /** What is planned, newest first: titles an admin wrote. */
  planned(): Promise<PlannedFeedback[]>
  /** Says "Me too" to something planned, or no longer. */
  meToo(plan: string, on: boolean): Promise<void>
}

/** Builds the writer's client. */
export function createFeedbackApi(options: FeedbackOptions = {}): FeedbackApi {
  const call = createFeedbackCall(options)
  return {
    mine: () => call('GET', '/api/feedback', readMine),
    send: async (body) => {
      await call('POST', '/api/feedback', nothing, body)
    },
    takeBack: async (id) => {
      await call('DELETE', `/api/feedback/${encodeURIComponent(id)}`, nothing)
    },
    planned: () => call('GET', '/api/feedback/planned', readPlanned),
    meToo: async (plan, on) => {
      await call(on ? 'PUT' : 'DELETE', `/api/feedback/planned/${encodeURIComponent(plan)}/me-too`, nothing)
    },
  }
}

/** The writer's client for the page origin. */
export const feedbackApi: FeedbackApi = createFeedbackApi()
