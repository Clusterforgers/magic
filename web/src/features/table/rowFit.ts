/** Which chips of a one-line row stand whole in its room: pure, so the row (`PodRow`) only measures and hides. */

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
 * are placed by what they say: a chip too wide for what is left does not keep a narrower one after it out.
 */
export function fitRow(items: readonly RowItem[], room: number, gap: number, reserve: number): RowFit {
  const kept = items.map(() => true)
  const short = items.map(() => false)
  const widthOf = (at: number): number => {
    const item = items[at]
    return item === undefined ? 0 : short[at] === true ? (item.short ?? item.width) : item.width
  }
  const taken = (): number => {
    const widths = items.flatMap((_, at) => (kept[at] === true ? [widthOf(at)] : []))
    return widths.reduce((sum, width) => sum + width, 0) + Math.max(0, widths.length - 1) * gap
  }
  const fits = (): boolean => taken() <= room
  const order = items.map((item, at) => ({ ...item, at })).sort((a, b) => a.give - b.give || a.at - b.at)
  const last = order.toReversed()
  for (const item of last.filter((one) => one.empty)) if (!fits()) kept[item.at] = false
  for (const item of last.filter((one) => one.short !== undefined && one.short < one.width))
    if (!fits()) short[item.at] = true
  if (fits()) return { kept, short: short.map((is, at) => is && kept[at] === true), more: 0 }
  const rest = order.filter((item) => !item.empty)
  for (const item of rest) kept[item.at] = false
  let left = room - reserve
  for (const item of rest) {
    const needs = widthOf(item.at) + gap
    if (needs > left) continue
    kept[item.at] = true
    left -= needs
  }
  const more = rest.filter((item) => kept[item.at] !== true).length
  return { kept, short: short.map((is, at) => is && kept[at] === true), more }
}
