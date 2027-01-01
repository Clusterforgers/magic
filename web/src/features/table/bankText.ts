/** The timer bank in words: how many clock extensions a seat holds, and that one was just spent. */

/** The extensions a seat holds in the fewest words: "2 timeouts". */
const timeoutsText = (bank: number): string => (bank === 1 ? '1 timeout' : `${bank} timeouts`)

/** The name of a seat's bank mark; `spent` is true for a few seconds after an extension was used. */
export function bankText(bank: number, spent: boolean): string {
  const held = `${timeoutsText(bank)} left`
  return spent ? `Timeout used, ${held}` : held
}

/** What a timeout is, what happens without one and how a seat earns one, a sentence each. */
export const TIMEOUT_WORDS: readonly string[] = [
  'A timeout is more time: when the clock runs out, one is spent and the clock goes on.',
  'With none left, the table answers for the player.',
  'Three own turns in a row in time earn one, up to three.',
]
