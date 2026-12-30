/**
 * The optional costs of a spell in plain words, as the ChooseCosts prompt shows them: each cost as the card prints it
 * ("Kicker {2}{R}"), the extra cost of a choice added up, and the rule that refuses a combination. A gift is offered
 * once per opponent as `SEAT_BASE + seat`, and the engine accepts one gift at most.
 */
import type {
  BarredCost,
  Color,
  CostsOptions,
  CostsTotal,
  ManaCost,
  ManaSymbol,
  OptionalCost,
} from '@/protocol/generated'
import { costText } from '../cardModel'
import { symbolText } from '../manaSymbols'
import { xLeftWords } from './numberChoice'

/** The first number among the costs that names a seat: a gift promised to an opponent (`gift::SEAT_BASE` in the engine). */
export const SEAT_BASE = 1 << 16

/** Whether the cost is a gift promised to an opponent. */
export const isGift = (cost: OptionalCost): boolean => cost.index >= SEAT_BASE

/** Every optional cost of the spell in the order of the card, those that cannot be paid now among them. */
export const printedCosts = ({ optional, barred }: CostsOptions): (OptionalCost | BarredCost)[] =>
  [...optional, ...(barred ?? [])].toSorted((one, other) => one.index - other.index)

/** Whether the only optional cost is a gift, offered once for each opponent: the player picks one of them or none. */
export const onlyGifts = (optional: readonly OptionalCost[]): boolean =>
  optional.length > 0 && optional.every(isGift)

/** The words of a gift ("Gift a card to player 2") with the name of the seat that gets it: "Gift a card to Bo". */
export const giftWords = (label: string, seatName: (seat: number) => string): string =>
  label.replace(
    /^(Gift .*to) player (\d+)$/u,
    (_, gift: string, player: string) => `${gift} ${seatName(Number(player) - 1)}`,
  )

/** The label of an optional cost, a gift with the name of the seat that gets it: "Gift a card to Bo". */
export function costLabel(cost: OptionalCost, seatName: (seat: number) => string): string {
  return isGift(cost) ? giftWords(cost.label, seatName) : cost.label
}

/** The keys that toggle the first ten costs, for a screen reader: "Press 1 to 3 to take a cost or leave it." */
export function costKeysWords(count: number): string {
  if (count <= 1) return 'Press 1 to take the cost or leave it.'
  if (count <= 9) return `Press 1 to ${count} to take a cost or leave it.`
  return 'Press 1 to 9, or 0, to take one of the first ten costs or leave it.'
}

/** Whether the costs offered are cards of the hand to splice onto the spell (CR 702.47), as the engine labels them. */
export const isSplice = (optional: readonly OptionalCost[]): boolean =>
  optional.length > 0 && optional.every((cost) => cost.label.startsWith('Splice '))

/** The live sentence: who asks, and what a player with no wish to pay more does; for splice, the cards to splice. */
export function costsSentence(asker: string, chosen: number, splice = false): string {
  if (splice) {
    if (chosen === 0) return `${asker}: choose the cards to reveal and splice onto it, or none.`
    return `${asker}: ${chosen === 1 ? '1 card' : `${chosen} cards`} to splice. Confirm, or change the choice.`
  }
  if (chosen === 0) return `${asker}: choose the optional costs to pay, or none.`
  return `${asker}: ${chosen === 1 ? '1 optional cost' : `${chosen} optional costs`} chosen. Confirm, or change the choice.`
}

const COLOR: Record<string, Color> = {
  W: 'White',
  U: 'Blue',
  B: 'Black',
  R: 'Red',
  G: 'Green',
}
const COLORS: readonly Color[] = ['White', 'Blue', 'Black', 'Red', 'Green']

/** The mana symbol written inside braces (`2`, `G`, `C`), or null for one the prompt does not draw (hybrid, X). */
export function parseSymbol(inner: string): ManaSymbol | null {
  if (/^\d+$/.test(inner)) return { Generic: Number(inner) }
  if (inner === 'C') return 'Colorless'
  const color = COLOR[inner]
  return color === undefined ? null : { Colored: color }
}

/** A piece of a cost as the card prints it: plain words, or one mana symbol (`inner` is the text inside the braces). */
export type LabelPiece = { text: string } | { symbol: ManaSymbol; inner: string }

/** The label cut into words and mana symbols, in order; a symbol the prompt cannot draw stays words with its braces. */
export function labelPieces(label: string): LabelPiece[] {
  const pieces: LabelPiece[] = []
  let words = ''
  for (const part of label.split(/(\{[^}]*\})/)) {
    const inner = /^\{([^}]*)\}$/.exec(part)?.[1]
    const symbol = inner === undefined ? null : parseSymbol(inner)
    if (inner !== undefined && symbol !== null) {
      if (words !== '') pieces.push({ text: words })
      words = ''
      pieces.push({ symbol, inner })
    } else {
      words += part
    }
  }
  if (words !== '') pieces.push({ text: words })
  return pieces
}

const totalOf = (options: CostsOptions, chosen: readonly number[]): CostsTotal | undefined =>
  options.totals?.find(
    (total) => total.costs.length === chosen.length && total.costs.every((cost) => chosen.includes(cost)),
  )

/** The whole mana cost with exactly the costs `chosen`, where the server worked it out. */
export function wholeCost(options: CostsOptions, chosen: readonly number[]): ManaCost | undefined {
  return totalOf(options, chosen)?.mana
}

/** A run of mana symbols in a label, and the name before it. */
const PRICED = /^([^{]*?)\s*((?:\{[^}]*\})+)/

/**
 * The line that takes an optional cost, with the whole cost of the spell in place of the cost it adds: "With kicker
 * {7}{U}{U}", "With kicker {4}{B}, sacrifice a creature". A cost without mana keeps its words before the whole cost;
 * without a total the line is the cost as the card prints it.
 */
export function withCostLine(cost: OptionalCost, whole: ManaCost | undefined): string {
  if (whole === undefined) return cost.label
  const [run, name = ''] = PRICED.exec(cost.label) ?? []
  if (run === undefined) return `${cost.label}, ${costText(whole)} in all`
  return `With ${name === '' ? 'the extra cost' : lowered(name)} ${costText(whole)}${cost.label.slice(run.length)}`
}

/** The line that leaves an optional cost out, with the whole cost of the spell: "Without kicker {2}{U}{U}". */
export function withoutCostLine(cost: OptionalCost, whole: ManaCost | undefined): string {
  if (whole === undefined) return 'No extra cost'
  const [, name = ''] = PRICED.exec(cost.label) ?? []
  return `${name === '' ? 'No extra cost' : `Without ${lowered(name)}`} ${costText(whole)}`
}

/** What an optional cost is called on a button: "kicker", and "the extra cost" for one without a name of its own. */
function costName(cost: OptionalCost): string {
  if (isGift(cost)) return cost.label.replace(/^Gift .* to /, 'a gift to ')
  const [, name = ''] = PRICED.exec(cost.label) ?? []
  return name === '' ? 'the extra cost' : lowered(name)
}

/**
 * The button that sends the costs `chosen`: "Cast without kicker" for a spell with one, "Cast with kicker", "Cast
 * without extras" and "Cast with 2 extras" for one with several; "Cast without splicing" for cards to splice.
 */
export function confirmCosts(
  options: CostsOptions,
  chosen: readonly number[],
  verb: 'Cast' | 'Activate' = 'Cast',
): string {
  const costs = printedCosts(options)
  const [only, ...more] = costs.filter((cost) => chosen.includes(cost.index))
  if (isSplice(costs)) {
    if (only === undefined) return `${verb} without splicing`
    return more.length === 0 ? `${verb} with 1 spliced card` : `${verb} with ${more.length + 1} spliced cards`
  }
  const [one] = costs
  if (only === undefined && one !== undefined && costs.every(isGift)) return `${verb} without a gift`
  if (only === undefined)
    return `${verb} without ${costs.length === 1 && one !== undefined ? costName(one) : 'extras'}`
  return more.length === 0 ? `${verb} with ${costName(only)}` : `${verb} with ${more.length + 1} extras`
}

const lowered = (name: string): string => name.charAt(0).toLowerCase() + name.slice(1)

/** What the chosen costs add to the cost of the spell: their mana added up, and the costs that are not mana. */
export interface ExtraCost {
  mana: ManaCost
  /** The parts that are not mana ("Gift to player 2", "Discard a card"), as the card prints them. */
  others: string[]
}

/**
 * The extra cost of the costs `labels`. A label with mana symbols adds them (generic mana summed, each colour counted)
 * and any part after its first comma is another cost; a label with no symbol is one cost as a whole.
 */
export function extraCost(labels: readonly string[]): ExtraCost {
  let generic = 0
  let colorless = 0
  const colored = new Map<Color, number>()
  const others: string[] = []
  for (const label of labels) {
    const pieces = labelPieces(label)
    const symbols = pieces.flatMap((piece) => ('symbol' in piece ? [piece.symbol] : []))
    if (symbols.length === 0) {
      others.push(label)
      continue
    }
    for (const symbol of symbols) {
      if (symbol === 'Colorless') colorless += 1
      else if (typeof symbol === 'string') continue
      else if ('Generic' in symbol) generic += symbol.Generic
      else if ('Colored' in symbol) colored.set(symbol.Colored, (colored.get(symbol.Colored) ?? 0) + 1)
    }
    const [, ...parts] = label.replace(/\{[^}]*\}/g, '').split(',')
    others.push(...parts.map((part) => part.trim()).filter((part) => part !== ''))
  }
  const mana: ManaCost = [
    ...(generic > 0 ? [{ Generic: generic } satisfies ManaSymbol] : []),
    ...COLORS.flatMap((color) =>
      Array.from({ length: colored.get(color) ?? 0 }, (): ManaSymbol => ({ Colored: color })),
    ),
    ...Array.from({ length: colorless }, (): ManaSymbol => 'Colorless'),
  ]
  return { mana, others }
}

/** The extra cost in words for a screen reader and the line under the toggles: "{2}{R}" and "Discard a card". */
export function extraCostWords({ mana, others }: ExtraCost): string {
  const symbols = mana.map((symbol) => `{${symbolText(symbol)}}`).join('')
  return [symbols, ...others].filter((part) => part !== '').join(' and ') || 'nothing'
}

/**
 * Why toggling `cost` on is refused with `chosen` taken, or undefined when it is allowed. The engine accepts one gift:
 * a second is refused until the first is taken back.
 */
export function refusal(
  cost: OptionalCost,
  chosen: readonly number[],
  optional: readonly OptionalCost[],
): string | undefined {
  if (chosen.includes(cost.index) || !isGift(cost)) return undefined
  const held = optional.find((other) => isGift(other) && chosen.includes(other.index))
  return held === undefined
    ? undefined
    : `Only one gift can be promised: take back "${held.label}" to choose "${cost.label}".`
}

/** The smallest set of `chosen` the server says cannot be paid, though each alone can. */
const shortSet = (options: CostsOptions, chosen: readonly number[]): CostsTotal | undefined =>
  options.totals
    ?.filter((total) => total.unpaid === true && total.costs.every((cost) => chosen.includes(cost)))
    .toSorted((one, other) => one.costs.length - other.costs.length)[0]

/**
 * Why the costs `chosen` cannot all be paid now, though each alone can, or undefined when they can: the whole cost and
 * the way out of it. Of a set the server does not tell (one of many costs), two that cannot be paid together are named.
 */
export function tooMuch(options: CostsOptions, chosen: readonly number[]): string | undefined {
  const total = totalOf(options, chosen)
  if (total === undefined) {
    const short = shortSet(options, chosen)
    if (short === undefined) return undefined
    const names = short.costs.flatMap((index) => {
      const cost = options.optional.find((one) => one.index === index)
      return cost === undefined ? [] : [cost.label]
    })
    return `You cannot pay for ${names.join(' and ')} together: ${costText(short.mana)} in all. Take one back.`
  }
  if (total.unpaid !== true) return undefined
  const all = chosen.length === 2 ? 'both' : `all ${chosen.length}`
  return `You cannot pay for ${all}: ${costText(total.mana)} in all. Take one back.`
}

/** The most X can still be with exactly the costs `chosen`, undefined when no X follows or the engine told none. */
export function xLeftWith(options: CostsOptions, chosen: readonly number[]): number | undefined {
  const set = costsAnswer(chosen)
  return options.x_left?.find(
    ({ costs }) => costs.length === set.length && costs.every((cost, at) => cost === set[at]),
  )?.x
}

/** `line` with the X its answer leaves: "Kicker {2}{R}, X up to 3". */
export function withXLeft(line: string, options: CostsOptions, chosen: readonly number[]): string {
  const left = xLeftWords(xLeftWith(options, chosen))
  return left === undefined ? line : `${line}, ${left}`
}

/** The indices of the chosen costs, in ascending order, as the answer lists them. */
export function costsAnswer(chosen: readonly number[]): number[] {
  return chosen.toSorted((a, b) => a - b)
}
