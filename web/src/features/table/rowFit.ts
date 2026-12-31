/** Which chips of a row of one or more lines stand whole in its room: pure, so the row (`PodRow`) only measures and hides. */

/** One chip of the row as it is measured. */
export interface RowItem {
  /** Its width in px. */
  width: number
  /** Its width as its sign alone, for a chip whose words give way before any chip does. */
  short?: number
  /** How soon it gives way: the highest first, then the last in the row; 0 for a chip that says something first. */
  give: number
  /** An empty zone: hidden without being counted, since nothing waits there. */
  empty: boolean
}

/** The chips that stand and how many of those that do not are worth a count. */
export interface RowFit {
  kept: boolean[]
  /** Those of them that stand as their sign alone. */
  short: boolean[]
  more: number
}

/**
 * The chips that fit `room` px whole, `gap` px apart. Empty zones give way first, then the words of chips with a shorter
 * form, the last first. Where the rest still does not fit, `reserve` px at the end are kept for its count and the chips
 * are placed by what they say: a chip too wide for what is left does not keep a narrower one after it out. With more
 * than one of `lines` the chips wrap in their order, and the count stands at the end of the last line they use.
 */
export function fitRow(
  items: readonly RowItem[],
  room: number,
  gap: number,
  reserve: number,
  lines = 1,
): RowFit {
  const kept = items.map(() => true)
  const short = items.map(() => false)
  const widthOf = (at: number): number => {
    const item = items[at]
    return item === undefined ? 0 : short[at] === true ? (item.short ?? item.width) : item.width
  }
  // Whether the chips that stand, wrapped as the browser wraps them, leave `spare` px free on the last line.
  const fits = (spare = 0): boolean => {
    let line = 1
    let used = 0
    for (const at of items.keys()) {
      if (kept[at] !== true) continue
      const width = widthOf(at)
      if (used > 0 && used + gap + width > room) {
        line += 1
        used = width
      } else used += used > 0 ? gap + width : width
      if (line > lines || used > room - (line === lines ? spare : 0)) return false
    }
    return true
  }
  // The chips of the last line in use, wrapped the same way.
  const lastLine = (): number[] => {
    let line: number[] = []
    let used = 0
    for (const at of items.keys()) {
      if (kept[at] !== true) continue
      const width = widthOf(at)
      if (used > 0 && used + gap + width <= room) {
        line.push(at)
        used += gap + width
      } else {
        line = [at]
        used = width
      }
    }
    return line
  }
  const order = items.map((item, at) => ({ ...item, at })).sort((a, b) => a.give - b.give || a.at - b.at)
  const last = order.toReversed()
  for (const item of last.filter((one) => one.empty)) if (!fits()) kept[item.at] = false
  for (const item of last.filter((one) => one.short !== undefined && one.short < one.width))
    if (!fits()) short[item.at] = true
  if (fits()) return { kept, short: short.map((is, at) => is && kept[at] === true), more: 0 }
  const rest = order.filter((item) => !item.empty)
  for (const item of rest) kept[item.at] = false
  for (const item of rest) {
    kept[item.at] = true
    if (!fits(reserve + gap)) kept[item.at] = false
  }
  // The count stands at the end of the last line in use, which may come before the last of `lines`: what it would lie on
  // gives way, the least of that line first.
  for (;;) {
    const line = lastLine()
    const used = line.reduce((sum, at) => sum + gap + widthOf(at), 0)
    if (line.length === 0 || used + reserve <= room) break
    const least = rest.findLast((item) => line.includes(item.at))
    if (least === undefined) break
    kept[least.at] = false
  }
  const more = rest.filter((item) => kept[item.at] !== true).length
  return { kept, short: short.map((is, at) => is && kept[at] === true), more }
}

/** Whether two fits show the same chips in the same form. */
export function sameFit(one: RowFit, other: RowFit): boolean {
  const same = (left: readonly boolean[], right: readonly boolean[]): boolean =>
    left.every((is, at) => is === right[at])
  return same(one.kept, other.kept) && same(one.short, other.short)
}
