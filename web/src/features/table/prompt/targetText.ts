/** The target prompt in plain words: what is asked, how many, and who or what each legal target is. */
import type { Ce7Fewer, ObjectView, PlayerId, Target } from '@/protocol/generated'
import { powerToughness } from '../cardModel'
import { countOf } from './combatText'

/** A key that is equal for equal targets, for maps and React keys. */
export function targetKey(target: Target): string {
  return 'Player' in target
    ? `player:${target.Player}`
    : `object:${target.Object.id}:${target.Object.counter}`
}

/** Whether two targets are the same player or the same object. */
export function sameTarget(a: Target, b: Target): boolean {
  return targetKey(a) === targetKey(b)
}

/** The targets of `legal` once each, in the order they first appear. */
export function distinctTargets(legal: readonly Target[]): Target[] {
  const seen = new Map<string, Target>()
  for (const target of legal) if (!seen.has(targetKey(target))) seen.set(targetKey(target), target)
  return [...seen.values()]
}

/**
 * The players among targets as their buttons stand: the opponents in turn order from the seat after `self`, then the
 * `allies`, then `self`, so the first button of a spell that hurts is never the caster's own.
 */
export function opponentsFirst<T extends { Player: PlayerId }>(
  players: readonly T[],
  self: PlayerId | null,
  allies: readonly PlayerId[] = [],
): T[] {
  if (self === null) return [...players]
  const side = (seat: PlayerId): number => (seat === self ? 2 : allies.includes(seat) ? 1 : 0)
  const place = ({ Player: seat }: T): number => side(seat) * 1000 + (seat > self ? seat - 500 : seat)
  return players.toSorted((a, b) => place(a) - place(b))
}

/**
 * The seats in the order their permanents stand among the targets of what `harms` them: as `opponentsFirst`. Any other
 * question names none, so its targets keep the order the game gave them.
 */
export function likelySeats(
  harms: boolean,
  seats: Iterable<PlayerId>,
  self: PlayerId | null,
  allies: readonly PlayerId[],
): PlayerId[] {
  if (!harms) return []
  return opponentsFirst(
    [...new Set(seats)].map((Player) => ({ Player })),
    self,
    allies,
  ).map(({ Player }) => Player)
}

/** How many targets are asked for: "1 target", "2 targets", "up to 2 targets", "1 to 3 targets". */
export function boundsWords(min: number, max: number): string {
  if (min === max) return countOf(max, 'target')
  if (min === 0) return `up to ${countOf(max, 'target')}`
  return `${min} to ${countOf(max, 'target')}`
}

/** The mana values of `legal` targets may add up to at most `most` ("with total mana value 3 or less"). */
export interface TotalRule {
  most: number
  /** The mana value of each legal target, in the order of `legal`. */
  values: readonly number[]
}

/** The mana value of `target` under `rule`, 0 for one the rule does not list. */
function totalOf(legal: readonly Target[], rule: TotalRule, target: Target): number {
  const at = legal.findIndex((candidate) => sameTarget(candidate, target))
  return at < 0 ? 0 : (rule.values[at] ?? 0)
}

/** The mana values of the chosen targets added up. */
export function chosenTotal(legal: readonly Target[], rule: TotalRule, chosen: readonly Target[]): number {
  return chosen.reduce((sum, target) => sum + totalOf(legal, rule, target), 0)
}

/** Whether `target` can join the chosen ones without their total going over the most; always without a rule. */
export function fitsTotal(
  legal: readonly Target[],
  rule: TotalRule | undefined,
  chosen: readonly Target[],
  target: Target,
): boolean {
  if (rule === undefined || chosen.some((picked) => sameTarget(picked, target))) return true
  return chosenTotal(legal, rule, chosen) + totalOf(legal, rule, target) <= rule.most
}

/** Whether what the chosen targets and `target` add to the cost can be paid for together (CR 601.2f). */
export function fitsTaxes(why: Ce7Fewer | undefined, chosen: readonly Target[], target: Target): boolean {
  if (typeof why !== 'object' || !('Ce8Capped' in why)) return true
  if (chosen.some((picked) => sameTarget(picked, target))) return true
  const all = [...chosen, target]
  const paid = why.Ce8Capped.taxes.filter((tax) =>
    tax.on.some((taxed) => all.some((picked) => sameTarget(picked, taxed))),
  )
  return (
    paid.reduce((sum, tax) => sum + tax.mana, 0) <= why.Ce8Capped.mana &&
    paid.reduce((sum, tax) => sum + tax.life, 0) <= why.Ce8Capped.life
  )
}

/** Why the engine offers fewer targets than the card allows; empty when it leaves out none for the cast. */
export function fewerWords(why: Ce7Fewer | undefined): string {
  if (why === undefined) return ''
  if (why === 'OnlyNow') return 'Only with these targets can you cast it now.'
  if (why === 'Ce8Taxed') return 'The other targets cost more than you can pay.'
  if ('Ce8Capped' in why) return 'Some of them together cost more than you can pay.'
  return `You can pay for ${why.PaidFor} target${why.PaidFor === 1 ? '' : 's'} at most.`
}

/** "Total mana value 2 of at most 3." for a prompt with a total; empty without one. */
export function totalWords(
  legal: readonly Target[],
  rule: TotalRule | undefined,
  chosen: readonly Target[],
): string {
  if (rule === undefined) return ''
  return `Total mana value ${chosenTotal(legal, rule, chosen)} of at most ${rule.most}.`
}

/** What a prompt knows when it speaks about the targets chosen so far. */
export interface TargetsAsked {
  /** Who asks: "Lightning Bolt" or "Mulldrifter's ability". */
  subject: string
  /** The specification in the words of a card ("target creature you control"); empty when the engine gave none. */
  wording: string
  /** What happens to what is chosen, in the words of the card ("Destroy target artifact."), when the server gave it. */
  question?: string | undefined
  min: number
  max: number
  /** How many targets are chosen so far. */
  chosen: number
}

/** The live sentence of the prompt: the question, which stays while targets are chosen; without one, what is chosen and what is left to do. */
export function targetsSentence(asked: TargetsAsked): string {
  const { subject, wording, question, min, max, chosen } = asked
  if (question !== undefined) return `${subject}: ${question}`
  if (chosen === 0) return `${subject}: choose ${wording === '' ? boundsWords(min, max) : wording}.`
  return `${subject}: ${targetsProgress(asked)}`
}

/** How many targets are chosen and what is left to do; empty while none is. */
export function targetsProgress({ min, max, chosen }: TargetsAsked): string {
  if (chosen === 0) return ''
  if (chosen < min) return `${chosen} of ${countOf(min, 'target')} chosen. Choose ${min - chosen} more.`
  const head = `${countOf(chosen, 'target')} chosen.`
  if (max === 1) return `${head} Confirm the target, or choose another.`
  if (chosen >= max) return `${head} Confirm the targets, or take one back.`
  return `${head} Confirm the targets, or choose up to ${max - chosen} more.`
}

/**
 * The live sentence of targets that say what X is: whom to choose, then the X they make and what is left to do. `brief`
 * leaves out what "Confirm X = 0" says as well, for a bar with one line.
 */
export function countedSentence(
  subject: string,
  wording: string,
  chosen: number,
  max: number,
  brief = false,
): string {
  if (chosen === 0)
    return `${subject}: choose ${wording === '' ? 'X targets' : wording}, up to ${max}.${brief ? '' : ' X is how many you choose.'}`
  return `${subject}: X is ${chosen}.${chosen < max ? ` Confirm, or choose up to ${max - chosen} more.` : ''}`
}

/** "Mulldrifter's", and "Grizzly Bears'" for a name that ends in an s. */
export function possessive(name: string): string {
  return name.endsWith('s') ? `${name}'` : `${name}'s`
}

/** Who is asking, as the sentence names it: the spell by its name, a triggered ability as its source's. */
export function subjectWords(name: string | undefined, triggered: boolean): string {
  if (name === undefined) return triggered ? 'A triggered ability' : 'Your spell'
  return triggered ? `${possessive(name)} ability` : name
}

/** The name of a seat, as it is given to a button that picks it. */
export type SeatNamer = (seat: PlayerId) => string

/** Whose a zone is, from the seat's name: "your" for the seat that reads it. */
const whose = (name: string): string => (name === 'You' ? 'your' : `${name}'s`)

/** Whose an object is or where it is: "Bo" on the battlefield, "on the stack, Bo", "in Bo's graveyard". */
function placeWords(object: ObjectView, seatName: SeatNamer): string {
  const { zone } = object
  if (zone === 'Battlefield') return seatName(object.controller)
  if (zone === 'Stack') return `on the stack, ${seatName(object.controller)}`
  if (zone === 'Exile') return 'in exile'
  if (zone === 'PhasedOut') return `phased out, ${seatName(object.controller)}`
  if ('Graveyard' in zone) return `in ${whose(seatName(zone.Graveyard))} graveyard`
  if ('Hand' in zone) return `in ${whose(seatName(zone.Hand))} hand`
  if ('Library' in zone) return `in ${whose(seatName(zone.Library))} library`
  return `in ${whose(seatName(zone.Command))} command zone`
}

/**
 * An object as a button names it: its name (`name`, which the caller may have numbered), its power and toughness, and
 * in brackets whose it is or where it is. An ability on the stack is named after its source.
 */
export function objectWords(object: ObjectView, name: string, seatName: SeatNamer): string {
  const stats = powerToughness(object)
  const base = `${object.kind === 'Ability' ? `${possessive(name)} ability` : name}${stats === null ? '' : ` ${stats}`}`
  return `${base} (${placeWords(object, seatName)})`
}
