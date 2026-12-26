/**
 * A payment that can be made in one way only is made at once (docs/ui-design.md): the flows it spares a press get a way
 * without it, and the one with it stays for the versions that ask.
 */

/** The commit from which a payment with one way asks nothing. */
export const PAID_AT_ONCE = 'd30efbd58'

const PAYS = /^(button (Confirm payment|Confirm\*)|key Enter)$/

/** The flows whose lands pay in one way only, with the Confirms that pay, counted from 0. */
const SPARED = {
  'cast-creature': [0],
  removal: [0],
  'burn-player': [0],
  'two-targets': [0],
  'burn-one-of-three': [0],
  steal: [0],
  'commander-cast': [0],
  'modal-spell': [0],
  'x-spell': [0],
  'divide-damage': [0],
  kicker: [0],
  'enters-color': [0],
  'sacrifice-cost': [0],
  flashback: [0],
  'scry-bottom': [0],
  'search-land': [0],
  'order-top': [0],
  'may-trigger': [0],
  'name-card': [0],
  'combat-trick': [0],
  'counter-spell': [0],
  'team-burn': [0],
  'team-help': [0],
  'cast-creature-keys': [0],
  'removal-keys': [0],
  'burn-player-keys': [0],
  'modal-spell-keys': [0],
  'vote-permanent': [0],
  'sacrifice-and-return': [0],
  'search-two-places': [0],
  'copy-new-target': [0],
  gift: [0],
  'up-to-one-mode': [0],
  foretell: [0],
  suspend: [0],
  mutate: [0],
  spree: [0],
  piles: [0],
  'pay-any-amount': [0],
  'one-from-each-graveyard': [0],
  escalate: [0],
  'x-of-targets': [0],
  'graveyard-ability': [0],
  'graveyard-full-hand': [0],
  'quick-targets': [0],
  'graveyard-cast': [0],
  'equal-triggers': [0],
  'divided-by-a-trigger': [0],
  'spree-copy': [0],
  'kicker-short': [0],
  'way-short': [0],
  'evoke-only': [0],
  'read-target': [0],
  'read-in-search': [0],
  'scry-two': [0],
  'take-a-pile': [0],
  'pay-for-a-study': [0],
  'cycling-only': [0],
  'exile-cast': [0, 1],
  'late-stack': [0],
  'late-wipe': [0],
}

/** `steps` without the presses that pay: the Confirms at the places `at`. */
export function withoutPayment(steps, at) {
  const confirms = steps.flatMap((line, index) => (PAYS.test(line) ? [index] : []))
  return steps.filter((_, index) => !at.some((place) => confirms[place] === index))
}

/** `flow` with a way without the payment for each way it still has, where the lands pay in one way only. */
export function paidAtOnce(flow) {
  const at = SPARED[flow.id]
  return at === undefined ? flow : madeAtOnce(flow, at)
}

/** `flow` with a way without the Confirms at the places `at` for each way it still has. */
export function madeAtOnce(flow, at) {
  const { steps, touch, ways = [{ name: 'path', steps, touch }], ...rest } = flow
  return {
    ...rest,
    ways: ways.flatMap((way) =>
      way.until === undefined
        ? [
            { ...way, until: PAID_AT_ONCE },
            {
              ...way,
              name: 'the payment made at once',
              since: PAID_AT_ONCE,
              steps: withoutPayment(way.steps, at),
              ...(way.touch === undefined ? {} : { touch: withoutPayment(way.touch, at) }),
            },
          ]
        : [way],
    ),
  }
}
