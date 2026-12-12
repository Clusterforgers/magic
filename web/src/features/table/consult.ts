/** Team consults on the opening hands (CR 805.3a): who the viewer may advise, and the advice a seat still faces. */
import type { ConsultNote, PlayState } from '@/play/store'
import type { MulliganStatus, ObjectId, OpeningAdvice, PlayerId, StateView } from '@/protocol/generated'
import { usePlay } from '@/features/game/gameContext'
import { teamOf, teammates } from '@/lib/teams'
import { useSeatNamer } from './names'

/** What a seat is deciding about its opening hand that a teammate may advise on, or null. */
function asked(status: MulliganStatus): 'keep' | number | null {
  if (status === 'Deciding') return 'keep'
  return typeof status === 'object' && 'Bottoming' in status ? status.Bottoming : null
}

/**
 * The teammates the viewer may advise now: at a table whose teams share their turns, during the opening hands, each
 * living teammate deciding to keep or choosing cards to bottom. The server checks the same (`tm1d_consulted`).
 */
export function consultable(state: PlayState): PlayerId[] {
  const { view, seat } = state
  if (view === null || seat === null || view.stage !== 'Mulligan') return []
  const teams = view.house_rules?.teams
  if (teams == null || teams.mode === 'teams') return []
  const mates = new Set(teammates(teams, seat))
  if (view.players.find((player) => player.seat === seat)?.lost != null) return []
  return view.players
    .filter(
      (player) =>
        mates.has(player.seat) &&
        player.lost === null &&
        asked(player.mulligan) !== null &&
        declaresAfter(view, player.seat) === null,
    )
    .map((player) => player.seat)
}

/** The advice `seat` was given that still fits its decision: the same mulligan and the same kind of question. */
export function currentAdvice(state: PlayState, seat: PlayerId): ConsultNote | null {
  const note = state.advice[seat]
  const player = state.view?.players.find((each) => each.seat === seat)
  if (note === undefined || player === undefined || note.mulligans !== player.mulligans) return null
  const question = asked(player.mulligan)
  if (question === null) return null
  const fits = typeof note.advice === 'string' ? question === 'keep' : question === note.advice.Bottom.length
  return fits ? note : null
}

/** The cards advice names for the bottom, or none. */
export function adviceCards(advice: OpeningAdvice): readonly ObjectId[] {
  return typeof advice === 'string' ? [] : advice.Bottom
}

/** "Ana suggests keeping." / "You suggested a mulligan." / "Ana suggests bottoming Forest and Island." */
export function adviceText(
  advice: OpeningAdvice,
  from: string,
  mine: boolean,
  card: (id: ObjectId) => string,
): string {
  const verb = mine ? 'suggested' : 'suggests'
  if (advice === 'Keep') return `${from} ${verb} keeping.`
  if (advice === 'Mulligan') return `${from} ${verb} a mulligan.`
  const names = advice.Bottom.map(card)
  const last = names.pop() ?? 'nothing'
  return `${from} ${verb} bottoming ${names.length === 0 ? last : `${names.join(', ')} and ${last}`}.`
}
/** The advice the viewer's teammate gave on the viewer's own opening decision that still fits it, or null. */
export function useOwnAdvice(): { text: string; cards: readonly ObjectId[] } | null {
  const note = usePlay((state) => (state.seat === null ? null : currentAdvice(state, state.seat)))
  const name = useSeatNamer()
  const names = usePlay((state) => state.objectsById)
  if (note === null) return null
  const text = adviceText(note.advice, name(note.from), false, (id) => names[id]?.name ?? 'a card')
  return { text, cards: adviceCards(note.advice) }
}

/**
 * The team a seat that is to declare keep or mulligan waits for, or null when it declares now: under shared team
 * turns the starting team declares first, then each other team in turn order (CR 103.5d, 805.3a). The server asks
 * the same (`declares_now`).
 */
export function declaresAfter(view: StateView | null, seat: PlayerId): number | null {
  const teams = view?.house_rules?.teams
  if (view == null || teams == null || teams.mode === 'teams' || view.stage !== 'Mulligan') return null
  const living = view.players.filter((player) => player.lost === null)
  if (living.find((player) => player.seat === seat)?.mulligan !== 'Deciding') return null
  const start = Math.max(
    0,
    living.findIndex((player) => player.seat === view.first_player),
  )
  const order = [...living.slice(start), ...living.slice(0, start)]
  const place = (who: PlayerId) => {
    const team = teamOf(teams, who)
    return order.findIndex(
      (player) => player.seat === who || (team !== null && teamOf(teams, player.seat) === team),
    )
  }
  const deciding = order
    .filter((player) => player.mulligan === 'Deciding')
    .map((player) => place(player.seat))
  if (deciding.length === 0) return null
  const first = Math.min(...deciding)
  const at = order[first]
  return place(seat) === first || at === undefined ? null : teamOf(teams, at.seat)
}
