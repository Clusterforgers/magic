/** The marks of a mana source chip: what its mana may pay for and what a use takes besides a tap. */
import type { ManaOption, Take } from '@/protocol/generated'
import { usesWords } from './spendRules'

/** One mark: the short word the chip shows and the sentence a screen reader and the tooltip get. */
export interface SourceMark {
  key: 'only' | 'life' | 'energy' | 'hand' | 'tap' | 'untap' | 'sacrifice' | 'exile'
  short: string
  words: string
}

type TakeKind = 'tap' | 'untap' | 'sacrifice' | 'exile'

const takeKind = (take: Take): TakeKind =>
  take.sacrifice === true
    ? 'sacrifice'
    : take.exile === true
      ? 'exile'
      : take.r120_untap === true
        ? 'untap'
        : 'tap'

const TAKE_WORDS: Record<TakeKind, (count: number) => string> = {
  tap: (count) => `taps ${count} more ${count === 1 ? 'permanent' : 'permanents'}`,
  untap: (count) => `untaps ${count} tapped ${count === 1 ? 'permanent' : 'permanents'}`,
  sacrifice: (count) => `sacrifices ${count} more ${count === 1 ? 'permanent' : 'permanents'}`,
  exile: (count) => `exiles ${count} ${count === 1 ? 'card' : 'cards'} from your hand`,
}

/** The most `amount` asks of any option, and whether every option asks it. */
function most(options: readonly ManaOption[], amount: (option: ManaOption) => number) {
  const amounts = options.map(amount)
  return { count: Math.max(0, ...amounts), all: amounts.every((one) => one > 0) }
}

/**
 * The marks of the options of one source, in a fixed order: `only` for restricted mana, then life, energy, a source
 * in the hand and the permanents or cards a use takes; a mark that only some ways carry says so in its words.
 */
export function sourceMarks(options: readonly ManaOption[]): SourceMark[] {
  const some = (all: boolean): string => (all ? '' : ' for some mana')
  const marks: SourceMark[] = []
  const bound = (option: ManaOption): boolean => usesWords(option.only ?? []) !== 'anything'
  const restricted = options.find(bound)
  if (restricted !== undefined) {
    const uses = `only for ${usesWords(restricted.only ?? [])}`
    const free = options.filter((option) => !bound(option))
    // Which part is bound is said, or the free mana beside it (Unclaimed Territory's colorless) seems to break the rule.
    const colors =
      free.every((option) => option.produces === 'Colorless') &&
      options.every((option) => !bound(option) || option.produces !== 'Colorless')
    const part = colors ? 'colors' : 'some'
    marks.push({
      key: 'only',
      short: free.length === 0 ? uses : `${part} ${uses}`,
      words: `${free.length === 0 ? 'mana' : 'some mana'} ${uses}`,
    })
  }
  const life = most(options, (option) => option.life ?? 0)
  if (life.count > 0) {
    marks.push({
      key: 'life',
      short: `${life.count} life`,
      words: `pays ${life.count} life${some(life.all)}`,
    })
  }
  const energy = most(options, (option) => option.energy ?? 0)
  if (energy.count > 0) {
    marks.push({
      key: 'energy',
      short: `${energy.count} energy`,
      words: `pays ${energy.count} energy${some(energy.all)}`,
    })
  }
  // A card of the hand that exiles itself for its mana (a Spirit Guide).
  if (options.some((option) => option.exile === true)) {
    marks.push({ key: 'hand', short: 'from hand', words: 'exiles it from your hand' })
  }
  for (const kind of ['tap', 'untap', 'sacrifice', 'exile'] as const) {
    const taken = most(options, (option) =>
      (option.takes ?? [])
        .filter((take) => takeKind(take) === kind)
        .reduce((sum, take) => sum + take.count, 0),
    )
    if (taken.count > 0) {
      marks.push({
        key: kind,
        short: `${kind} ${taken.count}`,
        words: `${TAKE_WORDS[kind](taken.count)}${some(taken.all)}`,
      })
    }
  }
  return marks
}
