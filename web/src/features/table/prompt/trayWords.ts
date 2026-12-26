/** The words of the trays of a scry, a surveil and an order: the places of the cards and what Confirm does. */
import { awayPile } from './lookText'
import type { Away } from './lookText'
import { ordinal } from './orderText'

/** The names of the trays. */
export const TRAY = {
  top: 'Keep on top',
  bottom: 'Put on the bottom',
  graveyard: 'Put in the graveyard',
} as const

/** What a press on a card of a tray does. */
export const TRAY_HINT = 'Press a card to move it'

/** The place of a card among `count` of a tray, from the top of the library: the first of the top is drawn next. */
export function placeCaption(place: number, count: number, top: boolean): string {
  if (top && place === 0) return 'Drawn next'
  return count < 2 ? '' : ordinal(place + 1)
}

const all = (count: number): string => (count === 1 ? 'it' : count === 2 ? 'both' : `all ${count}`)

/** What Confirm does with `top` cards kept and `away` cards sent away: "Keep it on top", "Put 1 on the bottom". */
export function confirmTrays(top: number, away: number, to: Away): string {
  if (away === 0) return `Keep ${all(top)} on top`
  return `Put ${top === 0 ? all(away) : away} ${awayPile(to)}`
}

/** What a scry or a surveil asks, the card named where there is one. */
export function trayQuestion(names: readonly string[], to: Away): string {
  const [only] = names
  if (names.length === 1 && only !== undefined) return `Keep ${only} on top, or put it ${awayPile(to)}?`
  return `Which cards go to the ${to}?`
}
