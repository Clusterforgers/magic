/** The players in the words of a question: the engine knows them by their seats ("seat 2"), the table by their names. */
import type { AskingView, Decision, PlayerId } from '@/protocol/generated'

/** `text` with the name of each player in place of their seat: "Have seat 2 lose 1 life?" is "Have Bo lose 1 life?". */
export function withSeatNames(text: string, seatName: (seat: PlayerId) => string): string {
  return text.replaceAll(/\bseat (\d+)\b/gu, (_, seat: string) => seatName(Number(seat) - 1))
}

/** `asking` with its question and answers naming the players; the same object where they name none. */
export function askingNamed(
  asking: AskingView | undefined,
  seatName: (seat: PlayerId) => string,
): AskingView | undefined {
  if (asking === undefined) return undefined
  const { question, yes, no } = asking
  const next = { ...asking }
  if (question !== undefined) next.question = withSeatNames(question, seatName)
  if (yes !== undefined) next.yes = withSeatNames(yes, seatName)
  if (no !== undefined) next.no = withSeatNames(no, seatName)
  return next.question === question && next.yes === yes && next.no === no ? asking : next
}

/** An option of a list, a player named in its words. */
function optionNamed(option: unknown, seatName: (seat: PlayerId) => string): unknown {
  if (typeof option !== 'object' || option === null || !('Label' in option)) return option
  return typeof option.Label === 'string'
    ? { ...option, Label: withSeatNames(option.Label, seatName) }
    : option
}

/** `decision` with the players named in the words of its own and of its options; the same object where they name none. */
export function decisionNamed(decision: Decision, seatName: (seat: PlayerId) => string): Decision {
  if (typeof decision.kind === 'string') return decision
  const [entry] = Object.entries(decision.kind) as [string, { text?: unknown; options?: unknown }][]
  if (entry === undefined) return decision
  const [kind, options] = entry
  const said = JSON.stringify([options.text, options.options])
  if (!/\bseat \d/u.test(said)) return decision
  const next = { ...options }
  if (typeof options.text === 'string') next.text = withSeatNames(options.text, seatName)
  if (Array.isArray(options.options))
    next.options = options.options.map((option) => optionNamed(option, seatName))
  return { ...decision, kind: { [kind]: next } as unknown as Decision['kind'] }
}
