/** The round since the viewer's last turn in a few words: what threatens them, what it cost them, who is out, what left the other boards by whose doing, and what each other seat did. */
import { describeLoss, lossNote } from '@/features/game/outcome'
import { shortCard } from '@/lib/shortCard'
import { briefName } from './commander'
import { sharesTurn } from '@/lib/teams'
import type { Gone, Round, Why } from '@/play/round'
import type { ObjectId, ObjectView, PlayerId, StateView } from '@/protocol/generated'
import { cards, countedNames } from './eventText'
import type { EventNames } from './eventText'
import { joinWords } from './nameWords'
import { possessive } from './prompt/targetText'
import { sentenceCase } from './speech'

/** One thing a round is told by: who or what did it, and what it did. */
export interface RecapItem {
  kind: 'threat' | 'most' | 'you' | 'gone' | 'out' | 'attacks' | 'new' | 'seat'
  who: string
  text: string
}

/** Whose round it is, and how many words there are for it. */
export interface RecapOptions {
  viewer: PlayerId
  /** Whether the life of `seat` is the viewer's too; only their own by default. */
  sharesLife?: (seat: PlayerId) => boolean
  /** The few words of the dock and the strip, which stand for some seconds; the log has room for the names. */
  brief?: boolean
}

/** The most different names one list says; the rest is a number. */
const NAMES_MOST = 4
const NAMES_BRIEF = 2

const COMMANDER_DAMAGE = 21

/** The most sides whose strength is said. */
const THREATS_MOST = 2

/** "Goblin ×15, Krenko and 3 more". */
function listed(all: readonly string[], most: number): string {
  const kinds = [...new Set(all)]
  if (kinds.length <= most) return countedNames(all)
  const shown = all.filter((name) => kinds.indexOf(name) < Math.max(1, most - 1))
  return `${countedNames(shown, ', ')} and ${all.length - shown.length} more`
}

function grouped<T, K>(all: readonly T[], keyOf: (one: T) => K): Map<K, T[]> {
  const groups = new Map<K, T[]>()
  for (const one of all) groups.set(keyOf(one), [...(groups.get(keyOf(one)) ?? []), one])
  return groups
}

const keyOf = (why: Why | null): string => (why === null ? '' : `${why.seat} ${why.card}`)

/** The words of a round for the viewer, what matters most first; none for a round in which nothing of it happened. */
export function recapOf(round: Round, names: EventNames, options: RecapOptions): RecapItem[] {
  const { viewer, brief = false, sharesLife = (seat: PlayerId) => seat === viewer } = options
  const most = brief ? NAMES_BRIEF : NAMES_MOST
  const said = brief ? shortCard : (card: string) => card
  const causeOf = (why: Why | null): string => {
    if (why === null) return ''
    const what = why.card === null ? 'attack' : said(why.card)
    return why.seat === undefined ? what : `${possessive(names.seat(why.seat))} ${what}`
  }
  const by = (why: Why | null): string => (why === null ? '' : ` (${causeOf(why)})`)
  // A commander is named before the others, a land after them.
  const rank = (one: Gone): number => (one.commander === true ? 0 : one.land === true ? 2 : 1)
  const namesOf = (gone: readonly Gone[], count = most): string => {
    const sorted = gone.toSorted((a, b) => rank(a) - rank(b))
    return listed(
      sorted.map((one) => said(one.name)),
      count,
    )
  }
  const out = new Set(round.out.map((one) => one.seat))
  const items: RecapItem[] = []

  const mine = round.gone.filter(
    (one) => one.seat === viewer && (one.to !== 'sacrificed' || one.why !== null),
  )
  const life = round.life.filter((one) => sharesLife(one.seat))
  const total = life.reduce((sum, one) => sum + one.amount, 0)
  const causes = [...grouped(life, (one) => keyOf(one.why)).values()]
    .map((some) => ({ why: some[0]?.why ?? null, amount: some.reduce((sum, one) => sum + one.amount, 0) }))
    .filter((one) => one.why !== null && Math.sign(one.amount) === Math.sign(total))
    .toSorted((a, b) => Math.abs(b.amount) - Math.abs(a.amount))
  const more = causes.length > most ? ' and more' : ''
  const costs = causes.slice(0, most).map((one) => causeOf(one.why))
  const taken = (to: 'hand' | 'away'): string =>
    [
      ...grouped(
        mine.filter((one) => (to === 'hand') === (one.to === 'hand')),
        (one) => keyOf(one.why),
      ).values(),
    ]
      .map((some) => `${namesOf(some)}${by(some[0]?.why ?? null)}`)
      .join(', ')
  const lost = taken('away')
  const back = taken('hand')
  const milled = round.milled.filter((seat) => seat === viewer).length
  const own = [
    ...(total === 0
      ? []
      : [
          `${total > 0 ? '+' : '−'}${Math.abs(total)} life${costs.length === 0 ? '' : ` (${costs.join(', ')}${more})`}`,
        ]),
    ...(lost === '' ? [] : [`lost ${lost}`]),
    ...(back === '' ? [] : [`back in hand: ${back}`]),
    ...(milled === 0 ? [] : [`${cards(milled)} milled`]),
  ]
  if (own.length > 0) items.push({ kind: 'you', who: names.seat(viewer), text: own.join('; ') })

  for (const { seat, reason } of round.out) {
    if (seat === viewer) continue
    const fell = { seat, name: names.seat }
    const how = brief
      ? `out (${lossNote(reason, names.fall?.(seat), fell)})`
      : describeLoss(reason, names.fall?.(seat), fell)
    items.push({ kind: 'out', who: names.seat(seat), text: how })
  }

  // What a player who is out takes along is no loss of its own, and what somebody gives up to pay is their own deed.
  const others = round.gone.filter(
    (one) => one.seat !== viewer && (one.seat === undefined || !out.has(one.seat)) && one.why !== null,
  )
  for (const some of grouped(others, (one) => keyOf(one.why)).values()) {
    // Many losses are numbers, and only the commanders among them names.
    const counted = brief && some.length > NAMES_BRIEF + 1
    const tally = (theirs: readonly Gone[]): string => {
      const leaders = theirs.filter((one) => one.commander === true).map((one) => briefName(one.name))
      return `${theirs.length}${leaders.length === 0 ? '' : ` (${joinWords(leaders)})`}`
    }
    const text = [...grouped(some, (one) => one.seat)]
      .map(([seat, theirs]) => {
        const what = counted ? tally(theirs) : namesOf(theirs)
        return seat === undefined ? `${what} gone` : `${names.seat(seat)} lost ${what}`
      })
      .join(', ')
    items.push({ kind: 'gone', who: causeOf(some[0]?.why ?? null), text })
  }

  // A creature they gave up themselves is gone all the same; a Treasure spent is none.
  const given = round.gone.filter(
    (one) =>
      one.seat !== undefined && one.seat !== viewer && !out.has(one.seat) && one.why === null && one.creature,
  )
  for (const [seat, theirs] of grouped(given, (one) => one.seat ?? viewer))
    items.push({ kind: 'gone', who: names.seat(seat), text: `sacrificed ${namesOf(theirs)}` })

  const seats = [...new Set([...round.casts, ...round.attacks].map((one) => one.seat))].filter(
    (seat) => seat !== viewer,
  )
  const aimsOf = (seat: PlayerId): Map<PlayerId, Round['attacks'][number][]> =>
    grouped(
      round.attacks.filter((one) => one.seat === seat),
      (one) => one.at,
    )
  if (brief) {
    const attacks = seats.flatMap((seat) => {
      const at = [...aimsOf(seat).keys()]
      return at.length === 0 ? [] : [`${names.seat(seat)} → ${at.map(names.seat).join(', ')}`]
    })
    if (attacks.length > 0) items.push({ kind: 'attacks', who: 'Attacks', text: attacks.join('; ') })
    // That nothing happened is told as well: silence reads as not known. Without a turn of theirs there is nothing to tell.
    const calm = [
      ...(attacks.length === 0 ? ['attacks'] : []),
      ...(mine.length + round.out.length === 0 && !items.some((one) => one.kind === 'gone')
        ? ['losses']
        : []),
    ]
    if (round.active !== undefined && calm.length > 0)
      items.push({ kind: 'attacks', who: sentenceCase(calm.join(', ')), text: 'none' })
    return items
  }
  for (const seat of seats) {
    const cast = round.casts.filter((one) => one.seat === seat).map((one) => one.card)
    const did = [
      ...(cast.length === 0 ? [] : [`cast ${listed(cast, most)}`]),
      ...[...aimsOf(seat)].map(
        ([at, some]) =>
          `attacked ${names.seat(at)} with ${listed(
            some.map((one) => one.card),
            most,
          )}`,
      ),
    ]
    items.push({ kind: 'seat', who: names.seat(seat), text: did.join('; ') })
  }
  return items
}

/** The most new permanents that are named. */
const NEW_MOST = 4

/** How much a permanent weighs among the new ones: a commander and a planeswalker first, then the strongest creatures. */
const weightOf = (object: ObjectView, commanders: ReadonlySet<ObjectId>): number =>
  commanders.has(object.id) || object.types.includes('Planeswalker') ? 1000 : (object.power ?? 0)

/**
 * What stands on the other boards that `isNew` to the viewer, the weightiest first: "Di's Teferi and Bo's Goblin ×2".
 * Empty where nothing came.
 */
export function newOf(
  view: StateView,
  objects: Readonly<Record<ObjectId, ObjectView>>,
  names: EventNames,
  viewer: PlayerId,
  isNew: (object: ObjectView) => boolean,
): RecapItem[] {
  const commanders = new Set(
    view.players.flatMap((player) => (player.commanders ?? []).map((one) => one.object)),
  )
  const came = Object.values(objects)
    .filter((object) => object.controller !== viewer && isNew(object))
    .toSorted((a, b) => weightOf(b, commanders) - weightOf(a, commanders))
  const kinds = [...grouped(came, (object) => `${object.controller} ${object.name}`).values()]
  const shown = kinds.slice(0, NEW_MOST)
  const rest = came.length - shown.flat().length
  const words = [...grouped(shown, (some) => some[0]?.controller)].map(
    ([seat, some]) =>
      `${seat === undefined ? '' : `${possessive(names.seat(seat))} `}${countedNames(
        some.flat().map((object) => shortCard(object.name) || 'face-down card'),
      )}`,
  )
  if (words.length === 0) return []
  return [{ kind: 'new', who: 'New', text: `${words.join(', ')}${rest === 0 ? '' : ` and ${rest} more`}` }]
}

const canAttack = (object: ObjectView): boolean =>
  object.zone === 'Battlefield' &&
  object.types.includes('Creature') &&
  !(object.keywords ?? []).some((word) => word.toLowerCase() === 'defender')

/**
 * What stands on the other side that could end the game for `viewer`: a side whose creatures have at least half as much
 * power together as the viewer has life, and a commander whose next hit would make its damage deadly. It adds up what
 * every seat sees on the table, and says nothing of what anybody could do beyond it. Where nothing is that close, the
 * strongest side is named with its power.
 */
export function threatsOf(
  view: StateView,
  objects: Readonly<Record<ObjectId, ObjectView>>,
  names: EventNames,
  viewer: PlayerId,
): RecapItem[] {
  const teams = view.house_rules?.teams
  const own = view.players.find((player) => player.seat === viewer)
  if (own === undefined || own.lost !== null) return []
  const friendly = (seat: PlayerId): boolean =>
    seat === viewer || (teams != null && teams.seats[seat] === teams.seats[viewer])
  const foes = view.players.filter((player) => player.lost === null && !friendly(player.seat))
  const creatures = Object.values(objects).filter(canAttack)
  const powerOf = (seats: readonly PlayerId[]): number =>
    creatures
      .filter((object) => seats.includes(object.controller))
      .reduce((sum, object) => sum + Math.max(0, object.power ?? 0), 0)
  // Who shares a turn attacks together.
  const sides = foes
    .filter((foe) => !foes.some((other) => other.seat < foe.seat && sharesTurn(teams, foe.seat, other.seat)))
    .map((foe) => foes.filter((other) => sharesTurn(teams, foe.seat, other.seat)).map((other) => other.seat))
  const ranked = sides
    .map((seats) => ({ seats, power: powerOf(seats) }))
    .toSorted((a, b) => b.power - a.power)
  const strong = ranked.filter(({ power }) => power > 0 && power * 2 >= own.life).slice(0, THREATS_MOST)
  const has = `${names.seat(viewer)} has ${own.life} life`
  const boards = strong.map(({ seats, power }, index): RecapItem => ({
    kind: 'threat',
    who: `${possessive(joinWords(seats.map(names.seat)))} creatures`,
    text: `${power} power${index === 0 ? `, ${has}` : ''}`,
  }))
  const deadly = own.commander_lethal ?? COMMANDER_DAMAGE
  const commanders = (own.commander_damage ?? []).flatMap(({ commander, name, damage }): RecapItem[] => {
    const now = objects[commander]
    if (now === undefined || !canAttack(now) || friendly(now.controller)) return []
    const power = now.power ?? 0
    if (power <= 0 || damage + power < deadly) return []
    const who = `${possessive(names.seat(now.controller))} ${briefName(name)}`
    return [{ kind: 'threat', who, text: `${damage} of ${deadly} commander damage, ${power} power` }]
  })
  if (commanders.length + boards.length > 0) return [...commanders, ...boards]
  const [first] = ranked
  if (first === undefined) return []
  const most =
    first.power === 0
      ? 'none'
      : `${joinWords(first.seats.map(names.seat))} ${first.power}${first.seats.length > 1 ? ' together' : ''}`
  return [{ kind: 'most', who: 'Most power', text: most }]
}
