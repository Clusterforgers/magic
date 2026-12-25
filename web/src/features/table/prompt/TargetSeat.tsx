/** What a player's button in a choice window adds to the name: the window covers the pods that say it. */
import { TeamBadge } from '@/components/TeamBadge'
import { usePlay } from '@/features/game/gameContext'
import { lifeHolder } from '@/lib/teams'
import type { PlayerId } from '@/protocol/generated'
import { isOut } from '../SeatOut'
import { useSeatTeam } from '../teamLife'

/** A seat's team and life (the team's in Two-Headed Giant); nothing for a seat out of the game. */
export function TargetSeat({ seat }: { seat: PlayerId }) {
  const team = useSeatTeam(seat)
  const life = usePlay((state) => {
    const holder = lifeHolder(state.view?.house_rules?.teams, seat)
    const player = state.view?.players.find((each) => each.seat === holder)
    return player === undefined || isOut(state, seat) ? null : player.life
  })
  return (
    <>
      {team === null || !team.badge ? null : <TeamBadge team={team.team} size="mini" />}
      {life === null ? null : (
        <span data-slot="target-life" className="font-semibold tabular-nums">
          <span className="sr-only">, life </span>
          {life}
        </span>
      )}
    </>
  )
}
