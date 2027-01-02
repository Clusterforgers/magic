/** What was true of each round of a recorded game: what the others did between two turns of the recorded player. */
import { readFrame } from '../lib/frame.mjs'
import { kindOf } from '../lib/table.mjs'
import { KINDS, NAMES } from './decks.mjs'

const onTable = (objects) => [...objects.values()].filter((one) => one.zone === 'Battlefield')
const isLand = (one) => one.types.length === 1 && one.types[0] === 'Land'
const isCreature = (one) => one.types.includes('Creature')

/** Equal words counted: "Goblin ×3". */
function counted(words) {
  const counts = new Map()
  for (const word of words) counts.set(word, (counts.get(word) ?? 0) + 1)
  return [...counts].map(([word, count]) => (count === 1 ? word : `${word} ×${count}`))
}

/** The strength of the creatures of `seat` that are not defenders. */
const powerOf = (objects, seat) =>
  onTable(objects)
    .filter(
      (one) =>
        one.controller === seat &&
        isCreature(one) &&
        !JSON.stringify(one.keywords ?? []).includes('Defender'),
    )
    .reduce((sum, one) => sum + Math.max(0, one.power ?? 0), 0)

/** The rounds of `game` whose player was asked for a play at their end, from the frames of its page. */
export function roundsOf(game, frames) {
  const { names = NAMES, teams } = KINDS[game.kind](game.from)
  const own = (seat) => seat === 0 || (teams !== undefined && teams[seat] === teams[0])
  let objects = new Map()
  let players = []
  let turn = null
  let round = null
  const found = []
  const nameOf = (id) => objects.get(id)?.name ?? round?.known.get(id)?.name ?? `#${id}`
  const begin = (t) => ({
    from: t,
    then: new Map(onTable(objects).map((one) => [one.id, one])),
    life: players.map((one) => one.life),
    known: new Map(objects),
    deeds: [],
    attacks: [],
    gone: new Map(),
    why: null,
  })
  const end = (t) => {
    const now = objects
    const table = new Map(onTable(now).map((one) => [one.id, one]))
    const line = (one) => `${names[one.controller]}'s ${one.name}`
    const big = (one) => (isCreature(one) ? `${line(one)} (${one.power}/${one.toughness})` : line(one))
    const left = [...round.then.values()].filter((one) => !table.has(one.id))
    const brief = [...round.gone].filter(([id]) => !round.then.has(id) && !table.has(id))
    const came = [...table.values()].filter((one) => !round.then.has(one.id))
    const both = [...table.values()].filter((one) => round.then.has(one.id))
    return {
      id: `${game.id}-${turn.number}`,
      game: game.id,
      turn: turn.number,
      from: round.from,
      at: t,
      seconds: Math.round((t - round.from) / 1000),
      cards: table.size,
      truth: {
        left: counted(
          left.filter((one) => !isLand(one)).map((one) => `${line(one)}${round.gone.get(one.id) ?? ''}`),
        ),
        'left though it came after your turn': counted(
          brief
            .map(([id, why]) => {
              const one = round.known.get(id)
              return one === undefined || isLand(one) ? null : `${line(one)}${why}`
            })
            .filter((one) => one !== null),
        ),
        'lands left': counted(left.filter(isLand).map(line)),
        came: counted(came.filter((one) => !isLand(one)).map(big)),
        taken: both
          .filter((one) => one.controller !== round.then.get(one.id).controller)
          .map(
            (one) => `${one.name}: ${names[round.then.get(one.id).controller]} to ${names[one.controller]}`,
          ),
        changed: both
          .filter((one) => isCreature(one) && round.then.get(one.id).power !== one.power)
          .map((one) => `${line(one)}: ${round.then.get(one.id).power} to ${one.power} power`),
        attacks: round.attacks,
        life: players.map(
          ({ life, lost }, seat) => `${names[seat]} ${round.life[seat]} to ${life}${lost ? ' (out)' : ''}`,
        ),
        'power on the board': names.map(
          (name, seat) =>
            `${name}: ${powerOf(now, seat)} with ${onTable(now).filter((one) => one.controller === seat && isCreature(one)).length} creatures`,
        ),
        'commander damage': players.map(
          (one, seat) => `${names[seat]}: ${JSON.stringify(one.commander_damage ?? [])}`,
        ),
        deeds: round.deeds,
      },
    }
  }
  const hear = (event, t) => {
    if (!('Public' in event) || typeof event.Public === 'string') return
    const [[kind, one]] = Object.entries(event.Public)
    if (kind === 'TurnBegan') {
      turn = { ...one }
      if (own(one.active)) return
      round ??= begin(t)
      round.deeds.push(`-- turn of ${names[one.active]}`)
    }
    if (round === null || turn === null) return
    if (kind === 'ResolutionBegan') round.why = nameOf(one.object)
    if (kind === 'StepBegan') round.why = /Damage/.test(one.step) ? 'combat' : null
    if (kind === 'SpellCast') {
      const targets = (objects.get(one.object)?.targets ?? [])
        .flat()
        .map((at) => ('Player' in at ? names[at.Player] : nameOf(at.Object?.id ?? at.Object)))
      const aim = targets.length === 0 ? '' : ` at ${targets.join(', ')}`
      round.deeds.push(`${names[one.player]} cast ${nameOf(one.object)}${aim}`)
    }
    if (kind === 'AttackersDeclared' && one.attackers.length > 0) {
      const at = new Map()
      for (const [id, target] of one.attackers) {
        const [[what, whom]] = Object.entries(target)
        const name = what === 'Player' ? names[whom] : nameOf(whom)
        at.set(name, [...(at.get(name) ?? []), nameOf(id)])
      }
      for (const [whom, who] of at)
        round.attacks.push(`${names[one.player]} attacked ${whom} with ${counted(who).join(', ')}`)
    }
    if (kind === 'CreatureDied') round.gone.set(one.object, ` (died: ${round.why ?? 'state'})`)
    if (kind === 'ZoneChanged' && one.from === 'Battlefield') {
      const to = typeof one.to === 'string' ? one.to : Object.keys(one.to)[0]
      round.gone.set(one.object, ` (to ${to}: ${round.why ?? one.cause ?? 'state'})`)
    }
    if (kind === 'PlayerLost') round.deeds.push(`${names[one.player]} is out`)
  }
  for (const { t, way, text } of frames) {
    if (way === 'out') continue
    const message = readFrame(text)
    if (message.type === 'Snapshot') {
      objects = new Map(message.state.objects.map((one) => [one.id, one]))
      players = message.state.players
      turn = message.state.turn
    } else if (message.type === 'Events') {
      // What is gone is told of by its name; what came is known before the events that name it are read.
      if (round !== null) for (const one of message.objects) round.known.set(one.id, one)
      const turned = message.events.findIndex(
        (event) => 'Public' in event && typeof event.Public !== 'string' && 'TurnBegan' in event.Public,
      )
      // A round begins on the table as the player's own turn left it.
      if (round === null && turned >= 0)
        for (const event of message.events.slice(0, turned + 1)) hear(event, t)
      for (const id of message.gone) objects.delete(id)
      for (const one of message.objects) objects.set(one.id, one)
      for (const event of message.events.slice(
        round !== null && turned >= 0 && round.from === t ? turned + 1 : 0,
      ))
        hear(event, t)
      players = message.table.players
    } else if (message.type === 'Decision' && round !== null && turn !== null && own(turn.active)) {
      if (kindOf(message.decision)[0] !== 'Priority') continue
      found.push(end(t))
      round = null
    }
  }
  return found
}
