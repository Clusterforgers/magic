/** Making a quick game on the server and what this tab keeps of it: the dialog and "Play again" share it. */
import { notePlayedDeck } from '@/features/again/playedDeck'
import { pickBotPrecons } from '@/features/create/form'
import { describeApiError } from '@/features/create/apiErrors'
import { saveInvites } from '@/lib/invites'
import { startOnArrival } from '@/lib/startOnArrival'
import { api, ApiError } from '@/net/api'
import type { Api } from '@/net/api'
import { decksApi } from '@/net/decks'
import type { DecksApi } from '@/net/decks'
import { cachedPrecons } from '@/net/listCache'
import { preconsApi } from '@/net/precons'
import type { PreconsApi } from '@/net/precons'
import { botsIn, gameFormatOf, quickRequest, saveSetup } from './quickPlay'
import type { PlayDeck, QuickSetup } from './quickPlay'

/** The calls a quick game is made with. */
export interface QuickPlayApis {
  games: Pick<Api, 'createGame' | 'listDecks'>
  precons: Pick<PreconsApi, 'list'>
  decks: Pick<DecksApi, 'list'>
}

/** The page's own clients. */
export const SHARED_APIS: QuickPlayApis = { games: api, precons: preconsApi, decks: decksApi }

/** Why no quick game stands, in words for the player. */
export class QuickGameError extends Error {}

/** The creator's seat of a game that was made. */
export interface QuickSeat {
  game: string
  token: string
}

/** Why a deck could not be played: its own trouble named, anything else in the create form's words. */
export function quickFailure(error: unknown, deck: PlayDeck): string {
  if (error instanceof QuickGameError) return error.message
  if (error instanceof ApiError && error.status === 422) return `${deck.name} has no cards a game can play.`
  if (error instanceof ApiError && error.code === 'unknown_deck')
    return `${deck.name} is no longer on the server. Reload the page to see the decks it has now.`
  return describeApiError(error)
}

/**
 * Makes the game of `setup` and remembers it for this tab; against bots its lobby starts by itself. The bots of a
 * Commander game draw their precons unless `setup` names them.
 */
export async function makeQuickGame(
  setup: Omit<QuickSetup, 'botDecks'> & Partial<Pick<QuickSetup, 'botDecks'>>,
  { games, precons }: Pick<QuickPlayApis, 'games' | 'precons'>,
): Promise<QuickSeat> {
  const { choice, deck, name } = setup
  const count = botsIn(choice)
  const commander = gameFormatOf(deck) === 'commander'
  let botDecks = setup.botDecks ?? []
  if (commander && count > 0 && botDecks.length === 0) {
    botDecks = pickBotPrecons((await cachedPrecons(precons)).precons, count, deck.id)
    if (botDecks.length === 0)
      throw new QuickGameError('This server has no Commander precon for the bots. Play with friends instead.')
  }
  const builtIn = commander ? [] : await games.listDecks()
  const created = await games.createGame(quickRequest(choice, name, deck, builtIn, botDecks))
  const seat = created.seats.find((made) => made.seat === 0)
  if (seat === undefined)
    throw new QuickGameError('The server made the game but gave no seat for you. Try again.')
  const bots = choice.against === 'bots'
  saveInvites({
    game: created.game,
    ...(bots || created.code === undefined ? {} : { code: created.code }),
    seats: [{ seat: 0, name, token: seat.token }],
  })
  saveSetup(created.game, { choice, deck, name, botDecks })
  notePlayedDeck(created.game, deck)
  if (bots) startOnArrival(created.game)
  return { game: created.game, token: seat.token }
}
