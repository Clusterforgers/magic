/** Whose creature attacks or blocks where a team that shares its turn declares as one. */
import { sharesTurn } from '@/lib/teams'
import type { ObjectId, ObjectView, PlayerId, Teams } from '@/protocol/generated'

/**
 * Whose creature `id` is in a declaration of `player` (`EventNames.fighter`): its controller, while that is `player` or
 * a teammate who shares the turn, else `player`, for the creature may have changed hands or gone since.
 */
export function fighterOf(
  teams: Teams | null | undefined,
  known: (id: ObjectId) => ObjectView | undefined,
): (id: ObjectId, player: PlayerId) => PlayerId {
  return (id, player) => {
    const seat = known(id)?.controller
    return seat !== undefined && sharesTurn(teams, seat, player) ? seat : player
  }
}
