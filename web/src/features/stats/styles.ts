/** The words of the playing styles: two poles for each axis, where a player stands and how sure that is. */
import { gamesText } from '@/features/games/format'
import type { StyleKey, StyleValue } from '@/protocol/generated'

/** The poles of an axis: `left` at -100, `right` at 100. */
export interface Poles {
  left: string
  right: string
}

/** The poles of every axis. Neither end is the better one. */
export const STYLES: Record<StyleKey, Poles> = {
  attack: { left: 'Keeps creatures home', right: 'Attacks' },
  pace: { left: 'Takes their time', right: 'Hits early' },
  focus: { left: 'Attacks everybody', right: 'Stays on one player' },
  answers: { left: 'Builds their own plan', right: 'Breaks up other plans' },
  size: { left: 'Many small creatures', right: 'One big creature' },
}

/** How far from the middle a value counts as one side. */
export const SIDE_FROM = 15

/** Which side of an axis a value is on: -1, 0 or 1. */
export const sideOf = (value: number): -1 | 0 | 1 => (value >= SIDE_FROM ? 1 : value <= -SIDE_FROM ? -1 : 0)

/** "Clearly: Attacks", "A little: Attacks" or "In the middle". */
export function placeText({ key, value }: StyleValue): string {
  const side = sideOf(value)
  if (side === 0) return 'In the middle'
  const pole = side < 0 ? STYLES[key].left : STYLES[key].right
  return `${Math.abs(value) >= 45 ? 'Clearly' : 'A little'}: ${pole}`
}

/**
 * "Sure, 40 games", "Fairly sure, 12 games" or "A first guess, 5 games". How sure it is speaks of the side, so a player
 * in the middle is "In the middle, 40 games".
 */
export const sureText = ({ value, sure, games }: StyleValue): string =>
  sideOf(value) === 0
    ? `In the middle, ${gamesText(games)}`
    : `${sure >= 65 ? 'Sure' : sure >= 40 ? 'Fairly sure' : 'A first guess'}, ${gamesText(games)}`

/** True for an axis this page has words for; a newer server may send others. */
export const isKnownStyle = (axis: StyleValue): boolean => Object.hasOwn(STYLES, axis.key)
