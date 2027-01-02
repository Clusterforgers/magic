/** The news of `?news=1`: of every four permanents one came, one grew and one changed hands since the viewer's last turn, in a round of an attack at them, a board wipe and a player who went out. */
import { NO_ROUND } from '@/play/round'
import type { Round } from '@/play/round'
import type { SinceTurn } from '@/play/sinceTurn'
import type { ObjectView } from '@/protocol/generated'

const KINDS = 4

/** What the others did meanwhile, at a table of four. */
const ROUND: Round = {
  ...NO_ROUND,
  casts: [{ seat: 3, id: -1, card: 'Blasphemous Act' }],
  attacks: [
    { seat: 1, id: -2, card: 'Kumena, Tyrant of Orazca', at: 2 },
    { seat: 2, id: -3, card: 'Gempalm Incinerator', at: 0 },
    { seat: 2, id: -4, card: 'Zada, Hedron Grinder', at: 1 },
  ],
  life: [{ seat: 0, amount: -7, why: { seat: 2, card: null } }],
  gone: [
    ['Youthful Valkyrie', 0],
    ['Deeproot Elite', 1],
    ['Kumena, Tyrant of Orazca', 1],
    ['Zada, Hedron Grinder', 2],
    ['Goblin', 2],
    ['Goblin', 2],
  ].map(([name, seat], at) => ({
    id: -10 - at,
    name: String(name),
    seat: Number(seat),
    owner: Number(seat),
    creature: true,
    commander: String(name).includes(','),
    why: { seat: 3, card: 'Blasphemous Act' },
    to: 'away',
  })),
}

/** The battlefield as the viewer's last turn left it, so that `objects` holds news of every kind. */
export function devNews(objects: readonly ObjectView[]): SinceTurn {
  const board = objects.filter((object) => object.zone === 'Battlefield')
  return {
    open: true,
    round: ROUND,
    then: new Map(
      board
        .filter((_, at) => at % KINDS !== 0)
        .map((object) => {
          const kind = board.indexOf(object) % KINDS
          return [
            object.id,
            {
              controller: kind === 1 ? object.controller + 1 : object.controller,
              size: kind === 2 ? 0 : Infinity,
            },
          ]
        }),
    ),
  }
}
