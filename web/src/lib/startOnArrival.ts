/**
 * The games made to start at once (against bots, with the deck already chosen): the lobby presses Ready for their
 * creator when it opens. Kept in memory, so a reload or a return to the lobby never presses Ready by itself.
 */
const waiting = new Set<string>()

/** Notes that `game` starts as soon as its creator's lobby opens. */
export const startOnArrival = (game: string): void => void waiting.add(game)

/** Whether `game` waits to start by itself. */
export const startsOnArrival = (game: string): boolean => waiting.has(game)

/** Takes the note of `game` back: it started, or the player acts by hand from here. */
export const arrived = (game: string): void => void waiting.delete(game)
