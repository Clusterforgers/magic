/** The words of the steps an announcement has taken, one chip each (`docs/ui-design.md`, Flows of several steps). */
import type { ObjectId, PlayerId, StepChoice, Target } from '@/protocol/generated'
import { counterName } from '../cardModel'
import { numberWord, optionLabel } from './choiceText'
import { giftWords } from './costsText'

/** Names what a step chose, as the viewer reads it. */
export interface StepNames {
  seat(seat: PlayerId): string
  object(id: ObjectId): string
}

/** The words of one step: on its chip, and in full. */
export interface StepWords {
  short: string
  full: string
}

/** The most names a chip lists; more are counted. */
const NAMED = 2

const same = (words: string): StepWords => ({ short: words, full: words })

/** `names` as a list, counted on the chip once there are more than `NAMED`. */
function listed(names: readonly string[], lead: string, noun: string): StepWords {
  const full = `${lead}${names.join(', ')}`
  return names.length > NAMED ? { short: `${lead}${names.length} ${noun}`, full } : same(full)
}

/** The words of what a step chose. */
export function stepWords(chose: StepChoice, viewer: PlayerId | null, names: StepNames): StepWords {
  const target = (one: Target): string =>
    'Player' in one ? names.seat(one.Player) : names.object(one.Object.id)
  if ('Option' in chose) return same(optionLabel(chose.Option, names.seat, viewer, names.object))
  if ('Costs' in chose) {
    const costs = chose.Costs.map((cost) => giftWords(cost, names.seat))
    const [only, ...others] = costs
    if (only === undefined) return same('No extra cost')
    return others.length === 0
      ? same(only)
      : { short: `${numberWord(costs.length)} extra costs`, full: costs.join(', ') }
  }
  if ('Times' in chose) return same(`${chose.Times.cost} ×${chose.Times.times}`)
  if ('Modes' in chose) {
    const words = chose.Modes.map((mode) => mode.replace(/\.$/, '')).map((mode) =>
      mode === '' ? 'A mode' : mode,
    )
    const [only, ...others] = words
    if (only === undefined) return same('No mode')
    return others.length === 0 ? same(only) : { short: `${words.length} modes`, full: words.join('; ') }
  }
  if ('X' in chose) return same(`X = ${chose.X}`)
  if ('Number' in chose) return same(`${chose.Number}`)
  if ('Targets' in chose) {
    return chose.Targets.length === 0 ? same('No target') : listed(chose.Targets.map(target), '→ ', 'targets')
  }
  if ('Cards' in chose) {
    const { cards, text } = chose.Cards
    if (cards.length === 0) return { short: 'No card', full: `${text} No card`.trim() }
    const words = listed(cards.map(names.object), '', 'cards')
    return { short: words.short, full: `${text} ${words.full}`.trim() }
  }
  if ('Pile' in chose) {
    const { name, cards } = chose.Pile
    const pile = `${name.slice(0, 1).toUpperCase()}${name.slice(1)}: `
    return cards.length === 0 ? same(`${pile}nothing`) : listed(cards.map(names.object), pile, 'cards')
  }
  if ('Counters' in chose) {
    const { counters, text } = chose.Counters
    const rows = counters.map(
      ({ on, counter, count }) => `${count} ${counterName(counter)} from ${names.object(on)}`,
    )
    const words = listed(rows, '', 'permanents')
    return {
      short: rows.length > NAMED ? 'Counters removed' : words.short,
      full: `${text} ${words.full}`.trim(),
    }
  }
  return listed(
    chose.Shares.map(([one, share]) => `${share} to ${target(one)}`),
    '',
    'shares',
  )
}

/** The words of a card that pays, beside one that is aimed at ("→ Hill Giant"). */
export const payingWords = ({ short, full }: StepWords): StepWords => ({ short: `Pays: ${short}`, full })

/** The words of the chip of a mode the question under it says again: what a press on it does instead. */
export const OTHER_MODE = 'Choose another mode'

const plain = (words: string): string => words.replace(/[.\s]+$/, '').toLowerCase()

/**
 * Whether the question `asked` already says what the chip's `words` do, so the chip would repeat it. The card names itself
 * where the question commands: "Boros Charm deals 4 damage to any target" under "Deal 4 damage to any target".
 */
export function saidAgain(words: string, asked: string): boolean {
  const [chip, question] = [plain(words), plain(asked)]
  if (chip === '' || question === '') return false
  // Without the asker's name ("Boros Charm: Deal…") and the verb.
  const act = (question.split(': ').at(-1) ?? '').split(' ').slice(1)
  return question.endsWith(chip) || (act.length > 2 && chip.endsWith(` ${act.join(' ')}`))
}
