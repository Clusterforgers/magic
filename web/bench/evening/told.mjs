/** What happened in a game, in short lines for whoever judges what a reader says of a picture. */

/** The events a player looks up for. */
export const LOOKS_AT = new Set([
  'SpellCast',
  'SpellResolved',
  'AbilityActivated',
  'AbilityTriggered',
  'LandPlayed',
  'AttackersDeclared',
  'BlockersDeclared',
  'DamageDealt',
  'CreatureDied',
  'LifeLost',
  'LifeGained',
  'PlayerLost',
  'PhaseBegan',
  'TurnBegan',
  'TokenCreated',
  'MonarchChanged',
  'GameEnded',
])
/** What says nothing to a player. */
const QUIET =
  /^(Mana|Priority|PermanentUn?[tT]apped|Step|Effect|Rule|Damage(Assigned|Cleared)|Library|Resolution(Began|Ended)|SpellPaid|AttackersChosen|FailedDraws|NothingToDo|UpkeepSettled|HandDealt|FocusShifted|DelayedTrigger)/
const PLAYERS = /^(player|controller|owner|seat|active|caster|by|attacker_player|Player|chooser|winner)$/
const OBJECTS =
  /^(object|source|spell|card|permanent|attacker|blocker|creature|id|ability|Object|Permanent|target|token)$/

/** `event` as one line, objects and seats by name; none for what a player does not notice. `old`: what just left. */
export function tell(event, seen, old = new Map()) {
  const [inside] = Object.values(event)
  if (typeof inside === 'string') return []
  const [[kind, fields]] = Object.entries(inside)
  if (QUIET.test(kind)) return []
  const nameOf = (id) => (seen.objects.get(id) ?? old.get(id))?.name ?? `#${id}`
  const say = (value, key) => {
    if (Array.isArray(value)) return `[${value.map((one) => say(one, key)).join(', ')}]`
    if (value !== null && typeof value === 'object')
      return Object.entries(value)
        .map(([name, one]) => `${name}=${say(one, name)}`)
        .join(' ')
    if (typeof value === 'number' && PLAYERS.test(key)) return seen.names[value] ?? value
    if (typeof value === 'number' && (OBJECTS.test(key) || value > 60)) return nameOf(value)
    return String(value)
  }
  return [`${kind} ${say(fields, kind)}`.slice(0, 260)]
}
