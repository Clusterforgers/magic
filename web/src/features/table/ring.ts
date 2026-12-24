/** The words of a seat's Ring (CR 701.54). Pure. */

/** What the emblem gives its Ring-bearer at each level, the lower ones included (CR 701.54c). */
const LEVELS: readonly string[] = [
  "It is legendary and creatures with greater power can't block it.",
  'Whenever it attacks, draw a card, then discard a card.',
  "A creature that blocks it is sacrificed by that creature's controller at end of combat.",
  'Whenever it deals combat damage to a player, each opponent loses 3 life.',
]

/** "Bo's Ring: level 2, Ring-bearer Elf" (or "no Ring-bearer"). */
export function ringWords(owner: string, level: number, bearer: string | undefined): string {
  return `${owner}'s Ring: level ${level}, ${bearer === undefined ? 'no Ring-bearer' : `Ring-bearer ${bearer}`}`
}

/** What a Ring of `level` does for its bearer, a sentence each. */
export const ringLines = (level: number): readonly string[] => LEVELS.slice(0, level)
