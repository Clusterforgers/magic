/**
 * The games whose lobby presses Ready for this player when it opens, because the press that led there said so: a game
 * against bots, which starts at once and shows no lobby on the way, and a table played again, whose lobby shows who is
 * still missing. Kept in memory, so a reload or a return to the lobby never presses Ready by itself.
 */
const waiting = new Map<string, 'start' | 'ready'>()

/** Notes that `game` starts as soon as its creator's lobby opens. */
export const startOnArrival = (game: string): void => void waiting.set(game, 'start')

/** Notes that this player comes to the lobby of `game` ready. */
export const readyOnArrival = (game: string): void => void waiting.set(game, 'ready')

/** Whether `game` waits to start by itself, with no lobby shown on the way. */
export const startsOnArrival = (game: string): boolean => waiting.get(game) === 'start'

/** Whether the lobby of `game` presses Ready when it opens. */
export const readiesOnArrival = (game: string): boolean => waiting.has(game)

/** Takes the note of `game` back: it started, or the player acts by hand from here. */
export const arrived = (game: string): void => void waiting.delete(game)
