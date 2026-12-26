/** The mana a seat can make now (`PlayerView.mana_now`, the engine's own reckoning) in the words of its pod. */
import type { ManaNowView, ManaPartView, ManaType } from '@/protocol/generated'
import { KINDS } from './manaMade'
import { usesWords } from './prompt/spendRules'

/** A kind of mana and the most of it a seat can make. */
export interface KindCount {
  type: ManaType
  count: number
}

/** The kinds a seat can make, most of each, in the order of a cost. */
export function kindsOf(now: ManaNowView): KindCount[] {
  return KINDS.flatMap((type, index) => {
    const count = now.kinds[index] ?? 0
    return count > 0 ? [{ type, count }] : []
  })
}

/** One line of the list behind the number: what makes the mana, and how much. */
export interface ManaLine {
  key: string
  what: string
  mana: string
}

/** Tokens whose name takes a plural as a word does. */
const TOKENS = new Set(['Treasure', 'Powerstone', 'Eldrazi Scion', 'Food', 'Clue'])

const several = (count: number, one: string): string => `${count} ${one}${count === 1 ? '' : 's'}`

/** What makes a part of the mana: "5 lands", "2 Treasures", "Ancient Tomb ×2", "Overflowing Mana", "In the pool". */
function sourceWords({ from, name = 'A card', count = 0 }: ManaPartView): string {
  switch (from) {
    case 'Pool':
      return 'In the pool'
    case 'Lands':
      return several(count, 'land')
    case 'Creatures':
      return several(count, 'creature')
    case 'Named':
      if (TOKENS.has(name)) return several(count, name)
      return count > 1 ? `${name} ×${count}` : name
    case 'Bonus':
      return name
  }
}

/** Where the mana comes from, one line for each part; a bonus has its sign, mana for some things alone says for which. */
export function manaLines(now: ManaNowView): ManaLine[] {
  return now.parts.map((part, at) => {
    const signed = part.from === 'Bonus' || part.only !== undefined
    const amount = part.mana < 0 ? `−${-part.mana}` : `${signed ? '+' : ''}${part.mana}`
    const only = part.only === undefined ? '' : `, only for ${usesWords(part.only)}`
    return { key: `${at}`, what: `${sourceWords(part)}${only}`, mana: amount }
  })
}

/** The number aloud with what it is made of: "10 mana now. 5 lands: 5. Overflowing Mana: +5." */
export function manaSpoken(now: ManaNowView): string {
  return [`${now.total} mana now`, ...manaLines(now).map(({ what, mana }) => `${what}: ${mana}`)]
    .map((line) => `${line}.`)
    .join(' ')
}
