/**
 * Targets of several kinds that one answer chooses ("Destroy target artifact. Exile target card from a graveyard."):
 * the question asked and the `later` ones the server sends with it. A press gives its target to the first part that is
 * open and takes it, so the parts are filled in any order the player likes. Pure.
 */
import type { Answer, AskingView, CardsOptions, Target, TargetOptions } from '@/protocol/generated'
import { answersWhenFull } from './home'
import { sameTarget, targetsSentence } from './targetText'

/** One kind of target asked for. */
export interface TargetPart {
  options: TargetOptions
  /** The parts whose targets this one may not name again. */
  apart: readonly number[]
  /** What it is for, in the card's words. */
  question?: string | undefined
  /** Its words in the text of the card that asks, as `AskingView::clause` has them. */
  clause?: readonly [number, number] | undefined
  /** It takes the card that pays a cost, not a target. */
  pays?: boolean
}

/** The targets chosen so far, part by part. */
export type Chosen = readonly (readonly Target[])[]

/** The parts of the question `options`, or null for one that stands alone. */
export function targetParts(options: TargetOptions, asking: AskingView | undefined): TargetPart[] | null {
  const later = asking?.later ?? []
  if (later.length === 0) return null
  return [
    { options, apart: [], question: asking?.question, clause: asking?.clause },
    ...later.map((one) => ({
      options: one.options,
      apart: one.apart ?? [],
      question: one.question,
      clause: one.clause,
    })),
  ]
}

/**
 * The card a cost takes and the target that follows it as one question ("Sacrifice an artifact: it deals 2 damage to
 * target player"), or null where the server asks for them apart. It joins them where no card can be both.
 */
export function costParts(options: CardsOptions, asking: AskingView | undefined): TargetPart[] | null {
  const then = asking?.as_one?.then
  if (then === undefined || !('Target' in then)) return null
  const { source, from, min, max, can_cancel } = options
  const legal = from.map((id): Target => ({ Object: { id, counter: 0 } }))
  const text = asking?.question ?? options.text ?? ''
  return [
    {
      options: { source, spec: 0, legal, min, max, can_cancel: can_cancel ?? false },
      apart: [],
      question: text,
      pays: true,
    },
    { options: then.Target, apart: [] },
  ]
}

const holds = (targets: readonly Target[], target: Target): boolean =>
  targets.some((other) => sameTarget(other, target))

/** Whether `part` still has room for a target. */
const isOpen = (part: TargetPart, chosen: readonly Target[]): boolean => chosen.length < part.options.max

/** Whether the part at `at` takes `target` beside what is chosen. */
function takes(parts: readonly TargetPart[], chosen: Chosen, at: number, target: Target): boolean {
  const part = parts[at]
  const own = chosen[at] ?? []
  if (part === undefined || !isOpen(part, own) || holds(own, target) || !holds(part.options.legal, target))
    return false
  // "Another target" holds both ways: a later part may be filled before the one it must differ from.
  return !parts.some(
    (other, place) =>
      (part.apart.includes(place) || other.apart.includes(at)) && holds(chosen[place] ?? [], target),
  )
}

/** The part a press on `target` fills; undefined where none is open to it. */
export function partFor(parts: readonly TargetPart[], chosen: Chosen, target: Target): number | undefined {
  const at = parts.findIndex((_, place) => takes(parts, chosen, place, target))
  return at === -1 ? undefined : at
}

/** `chosen` after a press on `target`: given to the first part that takes it, else taken back where it was given last. */
export function pressedTarget(parts: readonly TargetPart[], chosen: Chosen, target: Target): Chosen {
  const into = partFor(parts, chosen, target)
  if (into !== undefined) return chosen.map((own, at) => (at === into ? [...own, target] : own))
  const from = chosen.findLastIndex((own) => holds(own, target))
  return from === -1 ? chosen : withoutTarget(chosen, from, target)
}

/** `chosen` without `target` in the part `at`. */
export const withoutTarget = (chosen: Chosen, at: number, target: Target): Chosen =>
  chosen.map((own, place) => (place === at ? own.filter((other) => !sameTarget(other, target)) : own))

/** Whether every part has as many targets as it needs. */
export const partsReady = (parts: readonly TargetPart[], chosen: Chosen): boolean =>
  parts.every((part, at) => (chosen[at]?.length ?? 0) >= part.options.min)

/** The clause of the first part that has room: what a quote of the card marks; null where the card has none for it. */
export const partsClause = (parts: readonly TargetPart[], chosen: Chosen): TargetPart['clause'] | null =>
  parts.find((part, at) => isOpen(part, chosen[at] ?? []))?.clause ?? null

/** Whether the last press leaves nothing to choose, so that it answers as it does for one target. */
export const partsFull = (parts: readonly TargetPart[], chosen: Chosen): boolean =>
  parts.every(({ options }, at) => {
    const count = chosen[at]?.length ?? 0
    return options.max === 1 ? count === 1 : answersWhenFull(options, count, options.legal.length)
  })

/** The one answer: the targets of each part in the order the parts are announced. */
export const partsAnswer = (parts: readonly TargetPart[], chosen: Chosen): Answer => ({
  AsOne: chosen.map((targets, at) =>
    parts[at]?.pays === true
      ? { ChooseCards: targets.flatMap((target) => ('Object' in target ? [target.Object.id] : [])) }
      : { ChooseTargets: { Targets: [...targets] } },
  ),
})

/** What a part asks for, in the words the question for it alone has; `chosen` are its targets so far. */
function partWords({ options, question }: TargetPart, chosen: number): string {
  const { min, max, wording } = options
  const words = targetsSentence({ subject: '', wording: wording ?? '', question, min, max, chosen: 0 }).slice(
    2,
  )
  const whole = `${words.slice(0, 1).toUpperCase()}${words.slice(1)}`
  const bare = whole.replace(/\.$/u, '')
  return chosen === 0 ? `${bare}.` : `${bare} (${chosen} chosen).`
}

/**
 * What is still asked: the words of every part that has room, in their order. Where one target fits several of them the
 * first open one gets it, so the sentence says which comes first: "First: target creature gets +2/+2. Then: another
 * target creature gets -2/-2."
 */
export function partsSentence(subject: string, parts: readonly TargetPart[], chosen: Chosen): string {
  const open = parts.flatMap((part, at) => {
    const own = chosen[at] ?? []
    return isOpen(part, own) ? [{ part, words: partWords(part, own.length) }] : []
  })
  if (open.length === 0) return `${subject}: every target is chosen.`
  // The cost names its own question and mostly the target as well: what it leaves open is that both are pressed now.
  if (parts.some(({ pays }) => pays === true) && open.length === parts.length) {
    const [cost = '', ...rest] = open.map(({ words }) => words)
    const all = /\btarget\b/u.test(cost) ? [cost] : [cost, ...rest]
    const words = all.join(' ')
    return `${subject}: Choose both, in either order: ${words.slice(0, 1).toLowerCase()}${words.slice(1)}`
  }
  const first = open[0]?.part.options.legal ?? []
  const ordered = open.slice(1).some(({ part }) => first.some((target) => holds(part.options.legal, target)))
  const said = open.map(({ words }, place) => {
    if (!ordered) return words
    return `${place === 0 ? 'First' : 'Then'}: ${words.slice(0, 1).toLowerCase()}${words.slice(1)}`
  })
  return `${subject}: ${(ordered ? null : oneSentence(said)) ?? said.join(' ')}`
}

/**
 * Questions that say the same of each kind in one sentence: "Destroy target artifact, creature, enchantment and land.";
 * "target" stands before each where a kind is more than a word. Null where they say more than that.
 */
export function oneSentence(said: readonly string[]): string | null {
  const parts = said.map((words) => /^(\D* target )([^.,]+)\.$/u.exec(words))
  const verb = parts[0]?.[1]
  if (verb === undefined || parts.length < 2 || parts.some((part) => part?.[1] !== verb)) return null
  const kinds = parts.map((part) => part?.[2] ?? '')
  const plain = kinds.every((kind) => !kind.includes(' '))
  const named = kinds.map((kind, place) => (plain || place === 0 ? kind : `target ${kind}`))
  return `${verb}${named.slice(0, -1).join(', ')} and ${named.at(-1) ?? ''}.`
}

/** What a press on `target` does: the words of the part it fills, or that it is taken back. */
export function partTip(parts: readonly TargetPart[], chosen: Chosen, target: Target): string {
  const part = parts[partFor(parts, chosen, target) ?? -1]
  if (part === undefined) return 'Press to take it back'
  return `Press to ${part.pays === true ? 'pay' : 'target'} · ${partWords(part, 0)}`
}
