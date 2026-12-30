/** The timer bank in words: how many clock extensions a seat holds, and that one was just spent. */

/** The extensions a seat holds in the fewest words: "2 timeouts". */
export const timeoutsText = (bank: number): string => (bank === 1 ? '1 timeout' : `${bank} timeouts`)

/** The name of a seat's bank mark; `spent` is true for a few seconds after an extension was used. */
export function bankText(bank: number, spent: boolean): string {
  const held = `${timeoutsText(bank)} left`
  return spent ? `Timeout used, ${held}` : held
}
