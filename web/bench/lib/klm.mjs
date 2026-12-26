/** The keystroke-level model of docs/ui-measure.md: what a player who knows the way needs, in milliseconds. */

/** Seconds of each operator (Card, Moran and Newell; pointing by Fitts in the Shannon form). */
export const KLM = {
  mental: 1350,
  press: 200,
  key: 280,
  home: 400,
  scroll: 500,
  /** A press kept down until it counts as held. */
  hold: 500,
  mouse: { base: 230, perBit: 166 },
  touch: { base: 150, perBit: 110 },
}

/** The time to bring the pointer over `distance` px onto a target `size` px wide. */
export function pointing(distance, size, device = 'mouse') {
  const { base, perBit } = KLM[device]
  return distance === 0 ? 0 : base + perBit * Math.log2(distance / Math.max(1, size) + 1)
}

/**
 * The time of a path: each step has `asks` (the player faces a new question and decides), and either `keys` (how many it took) or a press
 * at `x`, `y` on a target whose smaller exposed side is `size`. The pointer starts in the middle of the window; one that
 * already rests on the target (within half its size) stays where it is.
 */
export function expertTime(steps, window, device = 'mouse') {
  let at = { x: window.width / 2, y: window.height / 2 }
  let total = 0
  let travel = 0
  for (const step of steps) {
    if (step.asks) total += KLM.mental
    if (step.keys !== undefined) {
      total += KLM.key * step.keys
      continue
    }
    if (step.scrolled === true) total += KLM.scroll
    const away = Math.hypot(step.x - at.x, step.y - at.y)
    const rests = away <= step.size / 2
    const distance = rests ? 0 : away
    travel += distance
    total += pointing(distance, step.size, device)
    if (step.how === 'wheel' || step.how === 'swipe') total += KLM.scroll
    else if (step.how !== 'rest') total += KLM.press
    if (step.how === 'hold') total += KLM.hold
    // A paste is one chord with the hands on the keys.
    if (step.paste !== undefined) total += 2 * KLM.home + 2 * KLM.key
    if (step.text !== undefined) total += 2 * KLM.home + step.text.length * KLM.key
    if (!rests) at = step
  }
  return { ms: Math.round(total), travel: Math.round(travel) }
}
