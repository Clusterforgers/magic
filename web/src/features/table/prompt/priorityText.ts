/** The Priority prompt in plain words. */
import { sharesTurn } from '@/lib/teams'
import type { PlayState } from '@/play/store'
import type {
  ManaOption,
  ObjectId,
  ObjectView,
  PlayerId,
  PriorityOptions,
  StateView,
} from '@/protocol/generated'

type Names = (seat: PlayerId) => string

/** The spell on top of the stack, which the player would be responding to. */
export interface StackTop {
  name: string
  controller: PlayerId
  /** It is an ability of that name's card, no spell. */
  ability?: boolean
}

/** The top of the stack, or null when it is empty; wrap in `useShallow`. */
export function topOfStack(state: PlayState): StackTop | null {
  const id = state.view?.stack.cards?.at(-1)
  const object = id === undefined ? undefined : state.objectsById[id]
  return object === undefined
    ? null
    : { name: object.name, controller: object.controller, ability: object.kind === 'Ability' }
}

/** "a", "a or b", "a, b or c". */
function orList(items: readonly string[]): string {
  const last = items.at(-1)
  if (last === undefined) return ''
  return items.length === 1 ? last : `${items.slice(0, -1).join(', ')} or ${last}`
}

/** What a seat held at its by-hand window reads: the clauses of its resolved card `card` are its to apply, then it goes on. */
export const byHandText = (card: string): string => `Apply ${card}'s text by hand, then continue.`

/** The players a sentence names one by one; more are counted. */
const NAMED = 3

/** "you", "you and Bo", "you and Invasion of Zendikar", "4 players": what Cy attacks, the viewer first, `battles` last. */
function attackedWords(
  seats: readonly PlayerId[],
  viewer: PlayerId,
  name: Names,
  battles: readonly string[],
): string {
  if (seats.length > NAMED)
    return seats.includes(viewer) ? `you and ${seats.length - 1} others` : `${seats.length} players`
  const words = [...seats.filter((seat) => seat !== viewer).map(name), ...battles]
  if (seats.includes(viewer)) words.unshift('you')
  const last = words.at(-1) ?? ''
  return words.length === 1 ? last : `${words.slice(0, -1).join(', ')} and ${last}`
}

/**
 * The moment of a turn a seat is asked at with nothing on the stack, where the turn alone does not say it: whom another
 * player attacks, the last moment before combat damage, the end of another's turn. Empty for every other moment, the
 * viewer's own main phases first of all.
 */
export function momentLead(
  view: StateView | null,
  objects: Readonly<Record<ObjectId, ObjectView>>,
  viewer: PlayerId,
  name: Names,
): string {
  if (view === null) return ''
  const { step, active } = view.turn
  const theirs = !sharesTurn(view.house_rules?.teams, viewer, active)
  const attackers = view.combat.attackers
  if (step === 'DeclareBlockers' && attackers.length > 0) return 'Before damage: '
  if (step === 'End' && theirs) return `End of ${name(active)}'s turn: `
  if (step !== 'DeclareAttackers' || !theirs) return ''
  const seats = attackers.flatMap(({ target }) => {
    const seat = 'Player' in target ? target.Player : objects[target.Planeswalker]?.controller
    return seat === undefined || seat === active ? [] : [seat]
  })
  // A battle the attacker controls themselves is no attack at a player.
  const battles = attackers.flatMap(({ target }) => {
    const battle = 'Player' in target ? undefined : objects[target.Planeswalker]
    return battle?.controller === active ? [battle.name] : []
  })
  const attacked = [...new Set(seats)].sort((a, b) => a - b)
  if (attacked.length + battles.length === 0) return ''
  return `${name(active)} attacks ${attackedWords(attacked, viewer, name, [...new Set(battles)])}: `
}

/**
 * The words that lead `priorityText` over a stack ("Responding to Bo's Giant Growth: "); over none those of the `moment`
 * (`momentLead`). An ability says that it is one ("Responding to your Kitchen Finks ability: ").
 */
export function priorityLead(top: StackTop | null, viewer: PlayerId, name: Names, moment = ''): string {
  if (top === null) return moment
  return `Responding to ${top.controller === viewer ? 'your' : `${name(top.controller)}'s`} ${top.name}${top.ability === true ? ' ability' : ''}: `
}

/**
 * What the player may do in a sentence short enough for the narrow dock ("Play a land or cast a spell, or go on."), led
 * over a non-empty stack by the spell they respond to ("Responding to Bo's Giant Growth: cast a spell, or let it
 * resolve.") and else by the `moment` ("Cy attacks you: cast a spell, or go on."). Tapping for mana is named only where it is all there is to do: a spell or an ability says it. `byHand` (the card the seat is
 * held at its by-hand window for, `PlayState.byHand`) says what is left to do by hand instead.
 * `idle` (`idleWords`) says why nothing can be played.
 */
export function priorityText(
  options: PriorityOptions,
  top: StackTop | null,
  viewer: PlayerId,
  name: Names,
  byHand: string | null = null,
  moment = '',
  idle = '',
): string {
  if (byHand !== null) return byHandText(byHand)
  // One short line, as Arena words it: the strip's corner already says who holds priority.
  const lead = priorityLead(top, viewer, name, moment)
  const say = (rest: string): string =>
    lead === '' ? rest.charAt(0).toUpperCase() + rest.slice(1) : lead + rest
  const acts = [
    options.playable_lands.length > 0 ? 'play a land' : null,
    options.castable.length > 0 || options.faces?.some((face) => face.prepared) === true
      ? 'cast a spell'
      : null,
    (options.abilities?.length ?? 0) > 0 ? 'use an ability' : null,
    (options.foretellable?.length ?? 0) > 0 ? 'foretell a card' : null,
    (options.suspendable?.length ?? 0) > 0 ? 'suspend a card' : null,
    (options.plottable?.length ?? 0) > 0 ? 'plot a card' : null,
    (options.r120_discardable?.length ?? 0) > 0 ? 'discard a card' : null,
    (options.turnable?.length ?? 0) > 0 ? 'turn a card face up' : null,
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
  const pass = top === null ? 'go on' : 'let it resolve'
  if (can.length === 0) {
    return options.can_pass
      ? // The reason stands in place of "go on", which the button says: the bar of a phone holds one of the two, in one
        // line, so before a reason the lead is as short as it goes.
        say(
          `${idle.startsWith(':') ? 'no play' : 'nothing to play'}${idle}${idle !== '' && top === null ? '.' : `; ${pass}.`}`,
        )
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
