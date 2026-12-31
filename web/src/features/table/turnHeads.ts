/** The heads of the turns in the log, in the words of the turn badge: "Bo's turn · Round 3". */
import type { LogEntry } from '@/play/store'
import { teamOf } from '@/lib/teams'
import type { PlayerId, StateView, Teams } from '@/protocol/generated'
import { turnParty, turnTeammate } from './selectors'
import { whoseTurn } from './turnText'

/** What of the view tells whose turns the log holds and where their rounds end. */
export type TurnsView = Pick<StateView, 'players' | 'first_player'> & {
  teams: Teams | null
  turn: Pick<StateView['turn'], 'number' | 'round'>
}

interface Began {
  seq: number
  number: number
  active: PlayerId
  extra: boolean
}

function beganIn(log: readonly LogEntry[]): Began[] {
  return log.flatMap(({ seq, event }) => {
    if (typeof event === 'string' || !('Public' in event)) return []
    const said = event.Public
    if (typeof said === 'string' || !('TurnBegan' in said)) return []
    const { number, active, extra } = said.TurnBegan
    return [{ seq, number, active, extra: extra === true }]
  })
}

/**
 * Whether a turn of `next` after one of `previous` opens a round, as the engine counts them (`GameState::opens_round`):
 * the order wraps round to or past the seat that just played, from the first player; by teams where they share a turn.
 */
function opensRound(view: TurnsView, previous: PlayerId, next: PlayerId): boolean {
  const { teams } = view
  const shared = teams?.mode === 'two_headed_giant' || teams?.mode === 'shared_turns'
  const at = (seat: PlayerId): number => (shared ? (teamOf(teams, seat) ?? 0) : seat)
  const count = shared ? Math.max(...teams.seats) + 1 : Math.max(view.players.length, 1)
  const place = (seat: PlayerId): number => (at(seat) + count - at(view.first_player)) % count
  return place(next) <= place(previous)
}

/**
 * The words over each turn of `log`, by the place of its line: whose turn and its round, as the badge said them then
 * (the team's in Two-Headed Giant). The rounds are counted back from the turn the view is in; a turn the count does not
 * reach has no entry.
 */
export function turnHeads(
  log: readonly LogEntry[],
  view: TurnsView,
  viewer: PlayerId | null,
  name: (seat: PlayerId) => string,
): Map<number, string> {
  const heads = new Map<number, string>()
  const turns = beganIn(log)
  let at = turns.findLastIndex((turn) => turn.number === view.turn.number)
  let { round } = view.turn
  for (let turn = turns[at]; turn !== undefined && round > 0; turn = turns[(at -= 1)]) {
    const shown = {
      view: { players: view.players, house_rules: { teams: view.teams }, turn: { active: turn.active } },
    } as unknown as { view: StateView }
    const { who } = whoseTurn(
      { active: turn.active, teammate: turnTeammate(shown), party: turnParty(shown) },
      viewer,
      name,
    )
    heads.set(turn.seq, `${turn.extra ? who.replace(/turn$/u, 'extra turn') : who} · Round ${round}`)
    const before = turns[at - 1]
    if (before === undefined || before.number !== turn.number - 1) break
    // An extra turn belongs to the round it was put into; the order goes on from the last turn that was none.
    if (turn.extra) continue
    const regular = turns.slice(0, at).findLast((one) => !one.extra)
    if (regular === undefined) break
    if (opensRound(view, regular.active, turn.active)) round -= 1
  }
  return heads
}
