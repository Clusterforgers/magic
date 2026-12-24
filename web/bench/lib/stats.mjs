/** Paired differences with intervals, and the word for what they show. */

/** A small generator with a seed, so a report is the same every time it is written. */
export function random(seed) {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

export const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length

export function median(values) {
  const sorted = [...values].sort((a, b) => a - b)
  const half = sorted.length >> 1
  return sorted.length % 2 === 1 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2
}

/** The mean of `differences` with its 95 % bootstrap interval; `weights` count a flow by how often it is played. */
export function interval(differences, weights = differences.map(() => 1), seed = 1, rounds = 2000) {
  const weighted = (picks) => {
    let sum = 0
    let weight = 0
    for (const index of picks) {
      sum += differences[index] * weights[index]
      weight += weights[index]
    }
    return sum / weight
  }
  const all = differences.map((_, index) => index)
  const next = random(seed)
  const means = Array.from({ length: rounds }, () =>
    weighted(all.map(() => Math.floor(next() * all.length))),
  ).sort((a, b) => a - b)
  return {
    mean: weighted(all),
    low: means[Math.floor(rounds * 0.025)],
    high: means[Math.ceil(rounds * 0.975) - 1],
    n: differences.length,
  }
}

/**
 * What an interval of `b - a` says about a measure where `better` is 'less' or 'more' and a change under `matters`
 * is not worth telling: 'better', 'worse', 'no difference' (the whole interval lies under `matters`) or 'unclear'.
 */
export function verdict({ mean: middle, low, high }, { better, matters }) {
  if (low > -matters && high < matters) return 'no difference'
  const excludesNone = low > 0 || high < 0
  if (excludesNone && Math.abs(middle) >= matters)
    return middle < 0 === (better === 'less') ? 'better' : 'worse'
  return 'unclear'
}

/** The Wilson 95 % interval of `hits` in `tries`. */
export function share(hits, tries) {
  if (tries === 0) return { mean: 0, low: 0, high: 1, n: 0 }
  const z = 1.96
  const p = hits / tries
  const spread = z * Math.sqrt((p * (1 - p)) / tries + (z * z) / (4 * tries * tries))
  const base = 1 + (z * z) / tries
  const middle = p + (z * z) / (2 * tries)
  return { mean: p, low: (middle - spread) / base, high: (middle + spread) / base, n: tries }
}
