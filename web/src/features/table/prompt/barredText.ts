/**
 * Why an option of an announcement cannot be chosen now, in the fewest words (docs/ui-design.md, Each kind): what the
 * player lacks, never a rule. Pure: it reads the engine's `Why` and the mana that is short.
 */
import type { BarredOption, ManaCost, Why } from '@/protocol/generated'
import { costText } from '../cardModel'
import { shortOfKind } from '../whyWords'
import { optionLabel } from './choiceText'

const lowerFirst = (text: string): string => text.charAt(0).toLowerCase() + text.slice(1)

/** What the player lacks for a part of a cost: "No artifact to sacrifice", else "You can't sacrifice 2 creatures". */
function partWords(needs: string): string {
  const said = needs.replace(/\.$/, '')
  const [, verb, what] = /^(Sacrifice|Discard|Exile) an? (.+)$/.exec(said) ?? []
  return verb === undefined ? `You can't ${lowerFirst(said)}` : `No ${what} to ${lowerFirst(verb)}`
}

/** The words under an option that cannot be chosen: "Needs {2} more", "No artifact to sacrifice". */
export function barredWords(why: Why, short: ManaCost | undefined): string {
  if (short !== undefined && short.length > 0) return `Needs ${costText(short)} more`
  if (typeof why === 'string') {
    switch (why) {
      case 'SorcerySpeed':
        return 'Only in your main phase with an empty stack'
      case 'OwnCondition':
        return 'Its condition is not met'
      case 'SummoningSick':
        return 'Not on the turn it came under your control'
      case 'Tapped':
        return 'It is tapped'
      case 'LimitSpent':
        return 'Already used as often as it allows'
      case 'OtherCost':
        return "You can't pay this cost"
      case 'NoWay':
        return "It can't be cast from here"
    }
  }
  if ('Mana' in why) {
    return `Costs ${costText(why.Mana.cost)}: you have ${why.Mana.at_hand} mana${shortOfKind(why.Mana)}`
  }
  if ('Part' in why) return partWords(why.Part.needs)
  if ('Target' in why) return `No target: needs ${why.Target.needs}`
  if ('Host' in why) return `Needs ${why.Host.needs}${why.Host.by === 'Mutate' ? '' : ' to enchant'}`
  if ('XTarget' in why) return `No target: needs ${why.XTarget.needs}`
  if ('LeastX' in why) return `X must be at least ${why.LeastX.least}`
  if ('ChosenColor' in why) return 'Not enough mana of the chosen color'
  if ('Unmet' in why) return `Only if ${why.Unmet.needs}`
  if ('Counters' in why) return `Needs ${why.Counters.needs} ${why.Counters.counter} counters`
  if ('SplitSecond' in why) return `${why.SplitSecond.name} stops it for now`
  const { name } = why.ForbiddenBy
  return name === undefined ? 'An effect stops it now' : `${name} stops it now`
}

/** One way or face of a card that cannot be played, as a sentence: "Evoke {1}{B}: needs {1} more." */
export function barredLine({ option, why, short }: BarredOption): string {
  const label = optionLabel(option, () => 'a player', null)
  return `${label}: ${lowerFirst(barredWords(why, short))}.`
}

/** `usable` and the `barred` entries in one list, each barred one at its place among them all. */
export function withBarred<T, B extends { at: number }>(
  usable: readonly T[],
  barred: readonly B[],
): (T | B)[] {
  const places = new Map(barred.map((entry) => [entry.at, entry]))
  const rest = [...usable]
  const all: (T | B)[] = []
  for (let place = 0; place < usable.length + barred.length; place += 1) {
    const next = places.get(place) ?? rest.shift()
    if (next !== undefined) all.push(next)
  }
  return all
}
