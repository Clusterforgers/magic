/** Pure facts about a card for the table: its row, cost pips, type line, frame colour, status words and spoken label. */
import type {
  AbilityDef,
  CombatView,
  Color,
  CounterKind,
  ManaCost,
  ManaSymbol,
  ManaType,
  ObjectId,
  ObjectView,
} from '@/protocol/generated'
import { BY_HAND } from '@/lib/byHand'
import { isUnattached } from '@/play/hosts'
import type { News } from '@/play/sinceTurn'
import { LIFE_PER_SYMBOL, shapeOf, symbolText } from './manaSymbols'
import type { Attach } from './attachMarks'
import { doorWords } from './rooms'
import type { Doors } from './rooms'
import type { Doing } from './doing'

/** Where a permanent sits on its controller's battlefield. */
export type RowKind = 'creatures' | 'other' | 'lands'

/** What a card is doing in the current combat. */
export type CombatRole = 'attacking' | 'blocked' | 'blocking'

/** How the decision layer marks a card; the table itself never sets one. */
export type Highlight = 'legal' | 'dimmed' | 'selected'

/** What a screen reader says for each mark. */
export const MARK_WORDS: Record<Highlight, string> = {
  legal: 'available',
  dimmed: 'not available',
  selected: 'selected',
}

/** The colour of a card frame: one colour, gold for several, grey for none. */
export type Frame = 'white' | 'blue' | 'black' | 'red' | 'green' | 'gold' | 'colorless'

/** The look of a mana symbol. */
export type PipTone = Frame | 'generic'

/** One mana symbol of a cost. */
export interface ManaPip {
  key: string
  /** The fill, or the upper left half of a split symbol. */
  tone: PipTone
  /** The fill of the lower right half of a split symbol: hybrid and monocolored hybrid. */
  split?: PipTone
  /** The letter, number or phi drawn in the symbol; for a split symbol, the one in its upper left half. */
  text: string
  /** The letter in the lower right half of a split symbol. */
  text2?: string
  /** True for a Phyrexian symbol, which carries the phi mark. */
  phyrexian?: boolean
  /** The symbol as a card prints it, without braces: "G", "2", "W/P". */
  symbol: string
  /** The symbol in words, for screen readers. */
  name: string
}

/** A creature is in the creature row even when it is also a land or an artifact; lands have a row; the rest share one. */
export function rowOf(object: ObjectView): RowKind {
  if (object.types.includes('Creature')) return 'creatures'
  if (object.types.includes('Land')) return 'lands'
  return 'other'
}

/** The combat role of `id`, or null when it takes no part. */
export function combatRoleOf(combat: CombatView, id: ObjectId): CombatRole | null {
  for (const attacker of combat.attackers) {
    if (attacker.object === id) return attacker.blocked ? 'blocked' : 'attacking'
    if (attacker.blockers.includes(id)) return 'blocking'
  }
  return null
}

const COLORS: readonly Color[] = ['White', 'Blue', 'Black', 'Red', 'Green']
const FRAME_OF: Record<Color, Frame> = {
  White: 'white',
  Blue: 'blue',
  Black: 'black',
  Red: 'red',
  Green: 'green',
}
const LETTER: Record<ManaType, string> = {
  White: 'W',
  Blue: 'U',
  Black: 'B',
  Red: 'R',
  Green: 'G',
  Colorless: 'C',
}

/** The letter that stands for a kind of mana: W, U, B, R, G or C. */
export function manaLetter(mana: ManaType): string {
  return LETTER[mana]
}

/** The colours in a colour set, which the wire sends as a bit mask in WUBRG order. */
export function colorsInSet(set: number): Color[] {
  return COLORS.filter((_, index) => (set & (1 << index)) !== 0)
}

/** The frame colour of a card from its current colours. */
export function frameOf(object: ObjectView): Frame {
  const [first, second] = object.colors
  if (first === undefined) return 'colorless'
  return second === undefined ? FRAME_OF[first] : 'gold'
}

/** The Phyrexian mark drawn over a symbol that life can pay. */
export const PHI = 'ϕ'

const colorWord = (color: Color): string => color.toLowerCase()

function pipOf(symbol: ManaSymbol, index: number): ManaPip {
  const shape = shapeOf(symbol)
  const base = { key: `${index}-${symbolText(symbol)}`, symbol: symbolText(symbol) }
  switch (shape.kind) {
    case 'generic':
      return { ...base, tone: 'generic', text: String(shape.count), name: `${shape.count} generic` }
    case 'colored':
      return { ...base, tone: FRAME_OF[shape.color], text: LETTER[shape.color], name: colorWord(shape.color) }
    case 'colorless':
      return { ...base, tone: 'colorless', text: LETTER.Colorless, name: 'colorless' }
    case 'hybrid': {
      const [a, b] = shape.colors
      return {
        ...base,
        tone: FRAME_OF[a],
        split: FRAME_OF[b],
        text: LETTER[a],
        text2: LETTER[b],
        name: `${colorWord(a)} or ${colorWord(b)} mana`,
      }
    }
    case 'monoHybrid':
      return {
        ...base,
        tone: 'generic',
        split: FRAME_OF[shape.color],
        text: '2',
        text2: LETTER[shape.color],
        name: `${colorWord(shape.color)} mana or 2 generic mana`,
      }
    case 'phyrexian':
      return {
        ...base,
        tone: FRAME_OF[shape.color],
        text: PHI,
        phyrexian: true,
        name: `${colorWord(shape.color)} mana or ${LIFE_PER_SYMBOL} life`,
      }
    case 'hybridPhyrexian': {
      const [a, b] = shape.colors
      return {
        ...base,
        tone: FRAME_OF[a],
        split: FRAME_OF[b],
        text: PHI,
        phyrexian: true,
        name: `${colorWord(a)} or ${colorWord(b)} mana or ${LIFE_PER_SYMBOL} life`,
      }
    }
    case 'colorlessHybrid':
      return {
        ...base,
        tone: 'colorless',
        split: FRAME_OF[shape.color],
        text: LETTER.Colorless,
        text2: LETTER[shape.color],
        name: `colorless or ${colorWord(shape.color)} mana`,
      }
    case 'colorlessPhyrexian':
      return {
        ...base,
        tone: 'colorless',
        text: PHI,
        phyrexian: true,
        name: `colorless mana or ${LIFE_PER_SYMBOL} life`,
      }
    case 'monoHybridPhyrexian':
    case 'colorlessHybridPhyrexian': {
      const mono = shape.kind === 'monoHybridPhyrexian'
      const half = mono
        ? `${colorWord(shape.color)} mana, 2 generic mana`
        : `colorless or ${colorWord(shape.color)} mana`
      return {
        ...base,
        tone: mono ? 'generic' : 'colorless',
        split: FRAME_OF[shape.color],
        text: PHI,
        phyrexian: true,
        name: `${half} or ${LIFE_PER_SYMBOL} life`,
      }
    }
    case 'snow':
      return { ...base, tone: 'colorless', text: 'S', name: 'mana from a snow source' }
  }
}

/** The symbols of a mana cost in card order, as the server sends them; a free cost is one zero. */
export function costPips(cost: ManaCost): ManaPip[] {
  const pips = cost.map(pipOf)
  return pips.length > 0 ? pips : [{ key: 'zero', tone: 'generic', text: '0', symbol: '0', name: 'zero' }]
}

/** Stands between the costs of the two halves of a split card. */
const OR: ManaPip = { key: 'or', tone: 'generic', text: '/', symbol: '/', name: 'or' }

/**
 * The symbols of what the card costs its owner now: for a split card the cost of each half, one of which is cast
 * (CR 709.3a), with a stroke between them. Null for a card without a cost.
 */
export function pricePips(
  object: Pick<ObjectView, 'mana_cost' | 'cost_now' | 'halves'>,
): readonly ManaPip[] | null {
  if (object.halves !== undefined && object.halves.length > 1) {
    return object.halves.flatMap((half, at) => {
      const pips = costPips(half).map((pip) => ({ ...pip, key: `${at}-${pip.key}` }))
      return at === 0 ? pips : [{ ...OR, key: `or-${at}` }, ...pips]
    })
  }
  const cost = costNow(object)
  return cost === null ? null : costPips(cost)
}

/** A cost as written on a card, such as '{2}{U}{R}' or '{2}{W/P}'. */
export function costText(cost: ManaCost): string {
  return costPips(cost)
    .map((pip) => `{${pip.symbol}}`)
    .join('')
}

/** "Legendary Creature — Elf Warrior". */
export function typeLine(object: ObjectView): string {
  const kinds = [...object.supertypes, ...object.types].join(' ')
  return object.subtypes.length === 0 ? kinds : `${kinds} — ${object.subtypes.join(' ')}`
}

/** "2/3" for a card with power and toughness, else null. */
export function powerToughness(object: ObjectView): string | null {
  return object.power === null || object.toughness === null ? null : `${object.power}/${object.toughness}`
}

/** The names of an object's keywords in the order the server sends them; none for a card that has none. */
export function keywordNames(object: ObjectView): readonly string[] {
  return object.keywords ?? []
}

/** "Flying, First strike" for a card with keywords, else null. */
export function keywordLine(object: ObjectView): string | null {
  const names = keywordNames(object)
  return names.length === 0 ? null : names.join(', ')
}

/** A kind of counter by its name: "+1/+1", "loyalty", "charge". */
export function counterName(kind: CounterKind): string {
  return typeof kind === 'string' ? kind : kind.Other
}

const countersOf = (object: ObjectView): readonly (readonly [CounterKind, number])[] => object.counters ?? []

/** The loyalty of a planeswalker, which its face shows as a number of its own, or null when it has none. */
export function loyaltyOf(object: ObjectView): number | null {
  const found = countersOf(object).find(([kind]) => kind === 'loyalty')
  return found === undefined ? null : found[1]
}

/** The counter a face shows in its stat box: a planeswalker's loyalty or a battle's defense. */
export interface StatCounter {
  kind: 'loyalty' | 'defense'
  count: number
}

const isDefense = (kind: CounterKind): boolean => typeof kind !== 'string' && kind.Other === 'defense'

/** The loyalty of a planeswalker, or the defense counters of a battle; null when it has neither. */
export function statCounterOf(object: ObjectView): StatCounter | null {
  const loyalty = loyaltyOf(object)
  if (loyalty !== null) return { kind: 'loyalty', count: loyalty }
  if (!object.types.includes('Battle')) return null
  const found = countersOf(object).find(([kind]) => isDefense(kind))
  return found === undefined ? null : { kind: 'defense', count: found[1] }
}

// The counters left to the stat box: loyalty, and a battle's defense.
const inStatBox = (object: ObjectView, kind: CounterKind): boolean =>
  kind === 'loyalty' || (isDefense(kind) && object.types.includes('Battle'))

/** A counter as a mark on a card (`counterMarks.ts` writes it): the kind's symbol and how many, tinted for the kinds that move power and toughness. */
export interface CounterChip {
  key: string
  /** The kind's symbol: "+1/+1", "−1/−1", a skull for poison, a bolt for charge, else its name. */
  symbol: string
  count: number
  tone: 'up' | 'down' | 'plain'
}

const COUNTER_SYMBOL: Partial<Record<string, string>> = {
  '+1/+1': '+1/+1',
  '-1/-1': '−1/−1',
  poison: '☠',
  charge: '⚡',
  shield: 'shld',
}

/** The counters of a permanent as chips, loyalty and a battle's defense left to the stat box. */
export function counterChips(object: ObjectView): CounterChip[] {
  return countersOf(object)
    .filter(([kind]) => !inStatBox(object, kind))
    .map(([kind, count]) => {
      const name = counterName(kind)
      return {
        key: name,
        symbol: COUNTER_SYMBOL[name] ?? name,
        count,
        tone: kind === '+1/+1' ? 'up' : kind === '-1/-1' ? 'down' : 'plain',
      }
    })
}

// The counters that change what happens to a permanent next: they are read before those that only add up.
const TELLING: ReadonlySet<string> = new Set(['stun', 'shield', 'finality', 'indestructible'])

/** The counter chips that fit `lines`, those that matter most first, and the kinds left out; in their own order when all fit. */
export function foldCounters(
  chips: readonly CounterChip[],
  lines: number,
): { shown: readonly CounterChip[]; rest: readonly CounterChip[] } {
  const room = Math.max(1, Math.floor(lines))
  if (chips.length <= room) return { shown: chips, rest: [] }
  const ranked = [...chips].sort((a, b) => Number(TELLING.has(b.key)) - Number(TELLING.has(a.key)))
  return { shown: ranked.slice(0, room), rest: ranked.slice(room) }
}

/** The same counters in words, loyalty and defense included, for a screen reader: "2 +1/+1 counters", "loyalty 3", "defense 4". */
export function counterWords(object: ObjectView): string[] {
  return countersOf(object).map(([kind, count]) =>
    inStatBox(object, kind)
      ? `${counterName(kind)} ${count}`
      : `${count} ${counterName(kind)} ${count === 1 ? 'counter' : 'counters'}`,
  )
}

/** What a permanent is attached to, copies or shows as another face, and what is attached to it, by name. */
export interface Links {
  /** What an Aura or Equipment is attached to: a permanent, or the player a Curse enchants. */
  host?: string | undefined
  /** The player who protects it (a battle), by seat name. */
  protector?: string | undefined
  /** The permanents attached to it, by name. */
  attached?: readonly string[] | undefined
  /** What each of them gives it, in the order they tuck: the marks of its foot stack. */
  attaches?: readonly Attach[] | undefined
  /** The same in words for its spoken name: "Rancor attached giving +2/+0 and trample"; replaces the names. */
  spoken?: readonly string[] | undefined
  /** The object it is a copy of, while the viewer can see that object. */
  copyOf?: string | undefined
  /** The front face of a card the permanent shows as another face. */
  frontFace?: string | undefined
  /** The creature it is paired with (soulbond); a hidden one is "a face-down creature". */
  partner?: string | undefined
  /** The two doors of a Room permanent, named by the card's faces. */
  doors?: Doors | undefined
  /** What resolved abilities left on it (`doing.ts`), what matters most first. */
  doing?: readonly Doing[] | undefined
  /** What is new about it since the viewer's last turn. */
  news?: CardNews | undefined
}

/** What is new about a permanent, or about `count` of a pile where not all of them are. */
export interface CardNews {
  what: News
  count?: number | undefined
  /** The controller has no turn now: that it cannot attack yet is no news of this turn, and "New" says why. */
  idle?: boolean | undefined
}

/** The word of `news` on a face: "New", or "3 new" of a pile. */
export function newsLabel({ what, count }: CardNews): string {
  return count === undefined ? what : `${count} ${what.toLowerCase()}`
}

const NEWS_WORDS: Record<News, string> = {
  New: 'new since your last turn',
  Grew: 'grew since your last turn',
  Taken: 'changed hands since your last turn',
}

/** The same in full words. */
export function newsWords({ what, count }: CardNews): string {
  return count === undefined ? NEWS_WORDS[what] : `${count} of them ${NEWS_WORDS[what]}`
}

/** How a battle names its protector: "battle protected by Bo". */
export function battleWords(protector: string): string {
  return `battle protected by ${protector}`
}

/** "attached to Grizzly Bears" for an Aura or Equipment; "Pacifism and Bonesplitter attached" for its host. */
export function linkWords({
  host,
  attached = [],
  spoken = [],
  partner,
  doors,
  protector,
  doing = [],
  news,
}: Links): string[] {
  const words: string[] = doing.map((one) => one.words)
  if (news !== undefined) words.unshift(newsWords(news))
  if (doors !== undefined) words.push(doorWords(doors))
  if (partner !== undefined) words.push(`paired with ${partner}`)
  if (protector !== undefined) words.push(battleWords(protector))
  if (host !== undefined) words.push(`attached to ${host}`)
  if (spoken.length > 0) words.push(...spoken)
  else if (attached.length > 0) words.push(`${attached.join(' and ')} attached`)
  return words
}

/** One ability as the rules text prints it. */
export function abilityText(ability: AbilityDef): string {
  return `{T}: Add {${LETTER[ability.Mana.produces]}}.`
}

/** One ability in words, for a screen reader. */
export function abilityWords(ability: AbilityDef): string {
  return `Tap: add ${ability.Mana.produces.toLowerCase()} mana`
}

/** How a state chip reads: plain, a warning, or quiet news that is no state of the card. */
export type ChipTone = 'plain' | 'danger' | 'quiet'

/** What a state chip is about: a picture gives each kind its own place and size. */
export type ChipKind = 'tapped' | 'sick' | 'damage' | 'role' | 'identity' | 'news'

/** One short state of a permanent, as a chip on its face. */
export interface StatusChip {
  label: string
  tone: ChipTone
  kind: ChipKind
}

/** Whether the damage marked on a permanent is as much as its toughness, which is above zero: it will be destroyed. */
export function isLethal(object: ObjectView): boolean {
  const damage = object.permanent?.damage ?? 0
  return damage > 0 && object.toughness !== null && object.toughness > 0 && damage >= object.toughness
}

/** Whether a permanent shows the back of its card: transformed, flipped, melded or a modal double-faced card cast as its back. */
export function showsBackFace(object: ObjectView): boolean {
  // The one unlocked door of a Room is its face in use, which is no back face.
  return object.zone === 'Battlefield' && object.permanent?.doors === undefined && (object.face ?? 0) > 0
}

/** The cards a merged permanent holds; 1 for any other object. */
const mergedCount = (object: ObjectView): number => object.merged?.length ?? 1

/** The chips of a permanent's state, as drawn on the card face. */
export function statusChips(object: ObjectView, role: CombatRole | null, news?: CardNews): StatusChip[] {
  const chips: StatusChip[] = []
  const add = (kind: ChipKind, label: string, tone: ChipTone = 'plain'): void => {
    chips.push({ label, tone, kind })
  }
  const state = object.permanent
  // First, so that a card with room for one mark says why nothing touches it.
  if (state?.phased_out === true) add('identity', 'Phased out')
  if (state?.tapped === true) add('tapped', 'Tapped')
  if (state?.summoning_sick === true && !(news?.idle === true && news.what === 'New')) add('sick', 'Sick')
  if (state !== null && state.damage > 0) {
    add('damage', `${state.damage} dmg`, isLethal(object) ? 'danger' : 'plain')
  }
  if (role === 'attacking') add('role', 'Attacking')
  if (role === 'blocked') add('role', 'Blocked')
  if (role === 'blocking') add('role', 'Blocking')
  if (object.face_down === true) add('identity', 'Face down')
  if (showsBackFace(object)) add('identity', 'Back face')
  // A card that is a copy says what it was (`doing.ts`); a token is only a copy.
  if (object.copy !== undefined && object.copy.printed === undefined) add('identity', 'Copy')
  if (mergedCount(object) > 1) add('identity', `Merged ×${mergedCount(object)}`)
  if (state?.exerted === true) add('identity', 'Exerted')
  if (state?.prepared === true) add('identity', 'Prepared')
  if (state?.suspected === true) add('identity', 'Suspected')
  if (state?.sector !== undefined) add('identity', `${state.sector} sector`)
  if (state?.sprocket !== undefined) add('identity', `Sprocket ${state.sprocket}`)
  if (state?.solved === true) add('identity', 'Solved')
  if (state?.level !== undefined) add('identity', `Level ${state.level}`)
  const stickers = object.stickers?.length ?? 0
  if (stickers > 0) add('identity', stickers === 1 ? 'Sticker' : `${stickers} stickers`)
  if (news !== undefined) add('news', newsLabel(news), 'quiet')
  return chips
}

/** The short labels of a permanent's state, as drawn on the card face. */
export function statusLabels(object: ObjectView, role: CombatRole | null): string[] {
  return statusChips(object, role).map((chip) => chip.label)
}

/** The same state in full words, for a screen reader and the preview; `links` names what a copy copies. */
export function statusWords(object: ObjectView, role: CombatRole | null, links: Links = {}): string[] {
  const words: string[] = []
  const state = object.permanent
  if (state?.tapped === true) words.push('tapped')
  if (state?.summoning_sick === true) words.push('summoning sick')
  if (state !== null && state.damage > 0) {
    words.push(`${state.damage} damage${isLethal(object) ? ', enough to destroy it' : ''}`)
  }
  if (role === 'attacking') words.push('attacking')
  if (role === 'blocked') words.push('attacking, blocked')
  if (role === 'blocking') words.push('blocking')
  if (object.face_down === true) words.push('face down')
  if (showsBackFace(object)) {
    words.push(links.frontFace === undefined ? 'back face' : `back face of ${links.frontFace}`)
  }
  if (object.copy !== undefined) words.push(links.copyOf === undefined ? 'copy' : `copy of ${links.copyOf}`)
  if (mergedCount(object) > 1) {
    words.push(`merged from ${(object.merged ?? []).map((part) => part.name).join(', ')}`)
  }
  if (state?.phased_out === true) words.push('phased out')
  if (state?.exerted === true) words.push('exerted')
  if (state?.prepared === true) words.push('prepared')
  if (state?.suspected === true) words.push('suspected')
  if (state?.sector !== undefined) words.push(`in the ${state.sector.toLowerCase()} sector`)
  if (state?.sprocket !== undefined) words.push(`on sprocket ${state.sprocket}`)
  if (state?.level !== undefined) words.push(`level ${state.level}`)
  if ((object.stickers?.length ?? 0) > 0) words.push(`stickers: ${(object.stickers ?? []).join('; ')}`)
  if (isUnattached(object)) words.push('unattached')
  return words
}

/**
 * The mana cost the card's owner pays now: the cost a rule drew anew (the Delves Unmaker draws the colors of a hero's
 * costs), else the printed cost.
 */
export function costNow(object: Pick<ObjectView, 'mana_cost' | 'cost_now'>): ManaCost | null {
  return object.cost_now ?? object.mana_cost
}

/** What the face of a card draws in words between its name and its numbers (`cardLabel`). */
export interface SeenFace {
  /** The states stand in words, not as signs. */
  states?: boolean
  /** The type line and the keywords stand on it. */
  type?: boolean
}

/**
 * Everything a screen reader needs from a card face. It opens with the words seen on the card, in their order, so a
 * player who speaks to the page finds a card by what it shows; the rest follows. `listKey` is the key that lists the
 * clauses left to the table.
 */
export function cardLabel(
  object: ObjectView,
  role: CombatRole | null,
  links: Links = {},
  listKey?: string,
  seen: SeenFace = {},
): string {
  const parts = [object.name]
  // The word on the face for a creature that came this turn is "Sick"; its sign says it in full.
  const sick = seen.states === true ? 'sick' : 'summoning sick'
  const states = statusWords(object, role, links).map((word) => (word === 'summoning sick' ? sick : word))
  if (seen.states === true) parts.push(...states)
  const kind = object.kind === 'Token' ? 'Token ' : ''
  const type = [kind + typeLine(object), ...keywordNames(object).map((name) => name.toLowerCase())]
  if (seen.type === true) parts.push(...type)
  const numbers = powerToughness(object)
  if (numbers !== null) parts.push(numbers)
  if (seen.states !== true) parts.push(...states)
  const cost = pricePips(object)
  if (cost !== null) {
    const spoken = (pips: readonly ManaPip[]) => pips.map((pip) => pip.name).join(', ')
    parts.push(`cost ${spoken(cost)}`)
    if (object.cost_now !== undefined && object.mana_cost !== null) {
      parts.push(`printed cost ${spoken(costPips(object.mana_cost))}`)
    }
  }
  if (seen.type !== true) parts.push(...type)
  parts.push(...object.abilities.map(abilityWords))
  parts.push(...counterWords(object), ...linkWords(links))
  if ((object.manual ?? []).length > 0) {
    parts.push(
      listKey === undefined
        ? `some rules are ${BY_HAND}`
        : `some rules are ${BY_HAND}, press ${listKey} to read them`,
    )
  }
  return parts.join(', ')
}
