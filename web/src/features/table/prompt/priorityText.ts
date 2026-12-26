/** The Priority prompt in plain words. */
import type { PlayState } from '@/play/store'
import type { ManaOption, ObjectId, PlayerId, PriorityOptions } from '@/protocol/generated'

type Names = (seat: PlayerId) => string

/** The spell on top of the stack, which the player would be responding to. */
export interface StackTop {
  name: string
  controller: PlayerId
}

/** The top of the stack, or null when it is empty; wrap in `useShallow`. */
export function topOfStack(state: PlayState): StackTop | null {
  const id = state.view?.stack.cards?.at(-1)
  const object = id === undefined ? undefined : state.objectsById[id]
  return object === undefined ? null : { name: object.name, controller: object.controller }
}

/** "a", "a or b", "a, b or c". */
function orList(items: readonly string[]): string {
  const last = items.at(-1)
  if (last === undefined) return ''
  return items.length === 1 ? last : `${items.slice(0, -1).join(', ')} or ${last}`
}

/** What a seat held at its by-hand window reads: the clauses of its resolved card `card` are its to apply, then it goes on. */
export const byHandText = (card: string): string => `Apply ${card}'s text by hand, then continue.`

/** The words that lead `priorityText` over a stack ("Responding to Bo's Giant Growth: "); empty over none. */
export function priorityLead(top: StackTop | null, viewer: PlayerId, name: Names): string {
  if (top === null) return ''
  return `Responding to ${top.controller === viewer ? 'your' : `${name(top.controller)}'s`} ${top.name}: `
}

/**
 * What the player may do in a sentence short enough for the narrow dock ("Play a land or cast a spell, or pass."), led
 * over a non-empty stack by the spell they respond to ("Responding to Bo's Giant Growth: cast a spell, or let it
 * resolve."). Tapping for mana is named only where it is all there is to do: a spell or an ability says it. `byHand` (the card the seat is
 * held at its by-hand window for, `PlayState.byHand`) says what is left to do by hand instead.
 */
export function priorityText(
  options: PriorityOptions,
  top: StackTop | null,
  viewer: PlayerId,
  name: Names,
  byHand: string | null = null,
): string {
  if (byHand !== null) return byHandText(byHand)
  // One short line, as Arena words it: the strip's corner already says who holds priority.
  const lead = priorityLead(top, viewer, name)
  const say = (rest: string): string =>
    lead === '' ? rest.charAt(0).toUpperCase() + rest.slice(1) : lead + rest
  const acts = [
    options.playable_lands.length > 0 ? 'play a land' : null,
    options.castable.length > 0 ? 'cast a spell' : null,
    (options.abilities?.length ?? 0) > 0 ? 'use an ability' : null,
    (options.unlockable?.length ?? 0) > 0 ? 'unlock a door' : null,
    (options.endable?.length ?? 0) > 0 ? 'pay to end an effect' : null,
    (options.ignorable?.length ?? 0) > 0 ? 'pay to ignore an effect' : null,
    (options.r114_payable?.length ?? 0) > 0 ? 'pay for an effect' : null,
    options.companion === true ? 'bring your companion to hand' : null,
  ].filter((what) => what !== null)
  // Mana alone is nothing to play: the lands stay lit, the sentence says that passing is the way on.
  const can =
    acts.length === 0 && options.mana_abilities.length > 0 && !options.can_pass ? ['tap for mana'] : acts
  // The primary button beside the sentence names what passing does ("Resolve Lightning Bolt").
  const pass = top === null ? 'pass' : 'let it resolve'
  if (can.length === 0) {
    return options.can_pass
      ? say(top === null ? 'nothing to play; pass to go on.' : `nothing to play; ${pass}.`)
      : say('no legal move.')
  }
  return options.can_pass ? say(`${orList(can)}, or ${pass}.`) : say(`${orList(can)}.`)
}

/** The legal mana abilities grouped by permanent, in the order the options list them. */
export function manaByPermanent(
  options: readonly ManaOption[],
): ReadonlyMap<ObjectId, readonly ManaOption[]> {
  const grouped = new Map<ObjectId, ManaOption[]>()
  for (const option of options) {
    const list = grouped.get(option.source.object)
    if (list === undefined) grouped.set(option.source.object, [option])
    else list.push(option)
  }
  return grouped
}
