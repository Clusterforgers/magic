/** The news of `?news=1`: of every four permanents one came, one grew and one changed hands since the viewer's last turn. */
import type { SinceTurn } from '@/play/sinceTurn'
import type { ObjectView } from '@/protocol/generated'

const KINDS = 4

/** The battlefield as the viewer's last turn left it, so that `objects` holds news of every kind. */
export function devNews(objects: readonly ObjectView[]): SinceTurn {
  const board = objects.filter((object) => object.zone === 'Battlefield')
  return {
    open: true,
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
