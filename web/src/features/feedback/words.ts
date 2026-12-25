/** The words of feedback: kinds, questions, pages, states, and what a failed call means to the writer. */
import { FeedbackError } from '@/net/feedback'
import type { FeedbackKind, FeedbackMark, FeedbackPage, FeedbackState } from '@/protocol/generated'

/** Most characters in each of the two boxes (`MAX_FEEDBACK_CHARS` of `mtg_protocol::rest`). */
export const MAX_CHARS = 200

/** The kinds as the window offers them; `card` leads to the card's own report. */
export type Choice = FeedbackKind | 'card'

/** Every choice, in the order offered. */
export const CHOICES: readonly Choice[] = ['wrong', 'hard', 'idea', 'card']

/** A choice as its button says it. */
export const CHOICE_LABEL: Record<Choice, string> = {
  wrong: 'Something is wrong',
  hard: 'Hard to use',
  idea: 'An idea',
  card: 'A card plays wrong',
}

/** The two questions of each kind. */
export const QUESTIONS: Record<FeedbackKind, readonly [first: string, second: string]> = {
  wrong: ['What happened?', 'What did you expect?'],
  hard: ['What did you want to do?', 'What got in the way?'],
  idea: ['What would you like?', 'When would you use it?'],
}

/** The pages as a player calls them, in the order of the admin's filter. */
export const PAGE_LABEL: Record<FeedbackPage, string> = {
  play: 'Play',
  create: 'Create game',
  lobby: 'Lobby',
  table: 'Table',
  watching: 'Watching',
  replay: 'Replay',
  games: 'My games',
  decks: 'Decks',
  builder: 'Deck builder',
  precons: 'Precons',
  review: 'Review cards',
  support: 'Card support',
  stats: 'Statistics',
  tournaments: 'Tournaments',
  delves: 'Delves',
  learn: 'Learn',
  account: 'Account',
  other: 'Another page',
}

/** What became of a piece. */
export const STATE_LABEL: Record<FeedbackState, string> = {
  new: 'New',
  planned: 'Planned',
  not_now: 'Not now',
  done: 'Done',
}

/** Why an admin should look closer. */
export const MARK_LABEL: Record<FeedbackMark, string> = {
  link: 'a link',
  orders: 'gives orders',
  posing: 'speaks as an admin or the system',
  odd_characters: 'hidden or odd characters',
}

/** How many characters a text has as the server counts them: whole characters, not the halves JavaScript counts. */
export const charsOf = (text: string): number => [...text].length

/** `text` cut to `most` whole characters. */
export const cutTo = (text: string, most: number): string =>
  charsOf(text) <= most ? text : [...text].slice(0, most).join('')

/** What to tell somebody whose feedback call failed. */
export function describeFeedbackError(error: unknown): string {
  if (!(error instanceof FeedbackError)) return 'Something went wrong. Try again.'
  switch (error.code) {
    case 'blank':
      return 'Write a few words first.'
    case 'too_long':
      return 'That is too long. Make it shorter.'
    case 'holds_key':
      return 'Your text holds the key of a seat or a sign-in. Take it out, then send again.'
    case 'copied_words':
      return "The title repeats the writer's words. Say it in your own."
    case 'unauthenticated':
      return 'Your session has ended. Sign in again; your text stays here.'
    case 'feedback_closed':
      return 'An admin closed feedback for your account.'
    case 'day_limit':
      return 'You sent all you can today. Your text stays here until tomorrow.'
    case 'open_limit':
      return 'Many of yours still wait for an answer. Take one back, or wait.'
    case 'box_full':
      return 'Too much waits to be read right now. Your text stays here; try again in a few days.'
    case 'rate_limited':
      return 'That was fast. Wait a minute, then try again.'
    case 'not_found':
      return 'That is gone already.'
    case 'answered':
      return 'This was answered meanwhile.'
    case 'forbidden':
      return 'Only an admin can do this.'
    case 'admin_account':
      return "An admin's own feedback stays open."
    case 'accounts_unavailable':
      return 'This server has no accounts, so it takes no feedback.'
    case 'network':
      return 'Could not reach the server. Your text stays here; try again.'
    default:
      return 'The server could not do that. Your text stays here; try again.'
  }
}
