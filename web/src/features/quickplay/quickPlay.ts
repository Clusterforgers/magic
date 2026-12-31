/** Starting a game from a deck in one step, as plain data: the choices, what is remembered of them and the request. */
import {
  chooseBotLevel,
  chooseBots,
  defaultDraft,
  editRule,
  resizeSeats,
  toRequest,
} from '@/features/create/form'
import { RANDOM_PRECON } from '@/features/game/randomDeck'
import type { KeyValueStore } from '@/lib/invites'
import { FREE_NEW_HANDS } from '@/lib/houseRules'
import type { GameFormat } from '@/lib/houseRules'
import type { BotLevel, CreateGameRequest, DeckInfo } from '@/net/api'

/** The deck a quick game is played with: what the server calls it, its name and the format it is checked in. */
export interface PlayDeck {
  /** A stored deck's id, `precon:<code>` or a random pool (`random:precon`). */
  id: string
  name: string
  /** The deck's own format: a Commander deck plays a Commander game, any other a Normal one. */
  format: string
}

/** The deck of a visitor who has none: a precon the server draws. */
export const ANY_PRECON: PlayDeck = { id: RANDOM_PRECON, name: 'Random precon', format: 'commander' }

/** Who sits in the other seats. */
export type Against = 'bots' | 'friends'

/** The choices of the dialog; the browser keeps the last ones. */
export interface QuickChoice {
  against: Against
  /** How many play, the creator included. */
  players: number
  level: BotLevel
  /** Every player takes as many new opening hands as they like, and none costs a card. */
  freeHands: boolean
}

/** The table sizes offered; the create form takes any other. */
export const TABLE_SIZES: readonly number[] = [2, 3, 4]

/** What the dialog opens with the first time: a pod of four against bots that play sensibly. */
export const FIRST_CHOICE: QuickChoice = { against: 'bots', players: 4, level: 'normal', freeHands: false }

const LEVELS: readonly BotLevel[] = ['easy', 'normal', 'hard', 'very_hard']
const KEY = 'magic.quickPlay'

function localStore(): KeyValueStore | null {
  try {
    return window.localStorage
  } catch {
    return null
  }
}

/** The choices of the last quick game, or the first ones when none were kept or they cannot be read. */
export function loadChoice(store: KeyValueStore | null = localStore()): QuickChoice {
  try {
    const kept: unknown = JSON.parse(store?.getItem(KEY) ?? 'null')
    if (typeof kept !== 'object' || kept === null) return FIRST_CHOICE
    const { against, players, level, freeHands } = kept as Partial<Record<keyof QuickChoice, unknown>>
    return {
      against: against === 'friends' ? 'friends' : 'bots',
      players: TABLE_SIZES.find((size) => size === players) ?? FIRST_CHOICE.players,
      level: LEVELS.find((known) => known === level) ?? FIRST_CHOICE.level,
      freeHands: freeHands === true,
    }
  } catch {
    return FIRST_CHOICE
  }
}

/** Whether a quick game was made in this browser before, so its choices are the player's own. */
export function hasChoice(store: KeyValueStore | null = localStore()): boolean {
  try {
    return typeof store?.getItem(KEY) === 'string'
  } catch {
    return false
  }
}

/** Who a choice puts opposite, in words: "1 bot", "3 bots", "Friends". */
export const againstText = (choice: QuickChoice): string =>
  choice.against === 'friends' ? 'Friends' : `${choice.players - 1} ${choice.players === 2 ? 'bot' : 'bots'}`

/** Keeps the choices for the next quick game; a browser that refuses is ignored. */
export function saveChoice(choice: QuickChoice, store: KeyValueStore | null = localStore()): void {
  try {
    store?.setItem(KEY, JSON.stringify(choice))
  } catch {
    // The next dialog opens with the first choices.
  }
}

const DECK_KEY = 'magic.quickPlay.deck'

/** The deck of the last quick game, for the next one to open on; null when there was none or it was a random one. */
export function loadLastDeck(store: KeyValueStore | null = localStore()): PlayDeck | null {
  try {
    const kept: unknown = JSON.parse(store?.getItem(DECK_KEY) ?? 'null')
    if (typeof kept !== 'object' || kept === null) return null
    const { id, name, format } = kept as Partial<Record<keyof PlayDeck, unknown>>
    if (typeof id !== 'string' || typeof name !== 'string' || typeof format !== 'string') return null
    return id === '' || id === ANY_PRECON.id ? null : { id, name, format }
  } catch {
    return null
  }
}

/** Keeps the deck of a quick game for the next one; a browser that refuses is ignored. */
export function saveLastDeck(deck: PlayDeck, store: KeyValueStore | null = localStore()): void {
  try {
    store?.setItem(DECK_KEY, JSON.stringify({ id: deck.id, name: deck.name, format: deck.format }))
  } catch {
    // The next quick game opens on a random precon.
  }
}

/** What a quick game was made from, so it can be played again. */
export interface QuickSetup {
  choice: QuickChoice
  deck: PlayDeck
  /** The name in the creator's seat. */
  name: string
  /** The precons the bots play in a Commander game; the same ones sit down again. */
  botDecks: readonly string[]
}

const MADE_KEY = 'magic.quickPlay.made'

function tabStore(): KeyValueStore | null {
  try {
    return window.sessionStorage
  } catch {
    return null
  }
}

/** Notes what the newest quick game of this tab was made from; a browser that refuses is ignored. */
export function saveSetup(game: string, setup: QuickSetup, store: KeyValueStore | null = tabStore()): void {
  try {
    store?.setItem(MADE_KEY, JSON.stringify({ game, setup }))
  } catch {
    // The end of the game offers the dialog instead.
  }
}

/** What `game` was made from; null when this tab did not make it as a quick game against bots. */
export function loadSetup(game: string, store: KeyValueStore | null = tabStore()): QuickSetup | null {
  try {
    const kept = JSON.parse(store?.getItem(MADE_KEY) ?? 'null') as { game: string; setup: QuickSetup } | null
    if (kept === null || kept.game !== game || kept.setup.choice.against !== 'bots') return null
    const { choice, deck, name, botDecks } = kept.setup
    const whole = [deck.id, deck.name, deck.format, name].every((text) => typeof text === 'string')
    return whole && Array.isArray(botDecks) ? { choice, deck, name, botDecks } : null
  } catch {
    return null
  }
}

/** Whether a deck is a precon, which every visitor may play, rather than one an account owns. */
export const isPrecon = (deck: Pick<PlayDeck, 'id'>): boolean => deck.id.startsWith('precon:')

/** The game format a deck plays in. */
export const gameFormatOf = (deck: Pick<PlayDeck, 'format'>): GameFormat =>
  deck.format === 'commander' ? 'commander' : 'normal'

/** How many bots the choice asks for. */
export const botsIn = (choice: QuickChoice): number => (choice.against === 'bots' ? choice.players - 1 : 0)

/**
 * The body for `POST /api/games`: the create form's own request with `deck` in the creator's seat. Against bots every
 * other seat is a bot and the game is not listed, since nobody can join it; with friends the seats are open and listed.
 * `botDecks` are the bots' precons of a Commander game, `decks` the built-in ones a Normal game's bots play.
 */
export function quickRequest(
  choice: QuickChoice,
  name: string,
  deck: PlayDeck,
  decks: readonly DeckInfo[],
  botDecks: readonly string[],
): CreateGameRequest {
  let draft = defaultDraft(decks, name, gameFormatOf(deck))
  draft = resizeSeats(draft, decks, choice.players)
  draft = chooseBotLevel(chooseBots(draft, botsIn(choice)), choice.level)
  draft = { ...draft, visibility: choice.against === 'bots' ? 'invite' : 'public' }
  if (choice.freeHands) draft = editRule(draft, 'free_mulligans', String(FREE_NEW_HANDS))
  const request = toRequest(draft, botDecks)
  return {
    ...request,
    seats: request.seats.map((seat, index) => (index === 0 ? { ...seat, deck: deck.id } : seat)),
  }
}
