/** Which functions some stretches of a page's time go to, out of a CPU profile. */

/** React's own steps and the browser's, which stand around every function of the app. */
const AROUND = /^\((root|program|idle)\)$/u

/**
 * Of `profile` (`Profiler.stop`), the ms inside `stretches` (pairs of page times) by function: `self` its own, `all` with
 * what it called. `zero` is the profiler's clock at the page's time 0, in microseconds.
 */
export function slowest(profile, stretches, zero, most = 150) {
  const nodes = new Map(profile.nodes.map((node) => [node.id, node]))
  const parent = new Map(
    profile.nodes.flatMap((node) => (node.children ?? []).map((child) => [child, node.id])),
  )
  const nameOf = (id) => {
    const { functionName, url, lineNumber } = nodes.get(id).callFrame
    const file = url
      .split('/')
      .at(-1)
      .replace(/-[\w-]{8}\.js.*$/u, '')
    return functionName === '' ? `anonymous ${file}:${lineNumber}` : `${functionName} ${file}`
  }
  const [self, all] = [new Map(), new Map()]
  const add = (map, key, ms) => map.set(key, (map.get(key) ?? 0) + ms)
  const sorted = stretches.toSorted((a, b) => a[0] - b[0])
  let at = profile.startTime
  let place = 0
  let inside = 0
  profile.samples.forEach((sample, index) => {
    at += profile.timeDeltas[index]
    const now = (at - zero) / 1000
    while (place < sorted.length && sorted[place][1] < now) place += 1
    if (place >= sorted.length || now < sorted[place][0]) return
    const ms = Math.min((profile.timeDeltas[index + 1] ?? 0) / 1000, 5)
    inside += ms
    const seen = new Set()
    add(self, nameOf(sample), ms)
    for (let id = sample; id !== undefined; id = parent.get(id)) {
      const name = nameOf(id)
      if (!seen.has(name) && !AROUND.test(nodes.get(id).callFrame.functionName)) add(all, name, ms)
      seen.add(name)
    }
  })
  const top = (map) =>
    [...map]
      .toSorted((a, b) => b[1] - a[1])
      .slice(0, most)
      .map(([name, ms]) => [name, Math.round(ms)])
  return { inside: Math.round(inside), self: top(self), all: top(all) }
}
