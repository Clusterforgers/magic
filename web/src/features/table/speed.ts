/** The words of a seat's speed (CR 702.179). Pure. */

/** The highest speed: max speed. */
export const MAX_SPEED = 4

/** "Bo's speed: 2" or "Bo's speed: 4, max speed". */
export function speedWords(owner: string, speed: number): string {
  return `${owner}'s speed: ${speed}${speed >= MAX_SPEED ? ', max speed' : ''}`
}

/** What a speed does (CR 702.179c, e): how it grows, or that the best is reached. */
export function speedLines(speed: number): readonly string[] {
  return [
    speed >= MAX_SPEED
      ? '"Max speed" abilities of this player work.'
      : `It goes up by 1 once on each of this player's turns, when an opponent loses life. At ${MAX_SPEED}, "Max speed" abilities work.`,
  ]
}
