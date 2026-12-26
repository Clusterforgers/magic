/**
 * The effects on a player in words (pure): each rule in force on the seat (`PlayerView.effects`) and each emblem in its
 * command zone, as a short label for the pod's chip and a sentence for its hover detail. Whether an effect helps or
 * hinders the seat is a word and an icon on the chip as well as a colour, never the colour alone.
 */
import type { Color, ObjectId, ObjectView, PlayerEffect, PlayerId, PlayerView } from '@/protocol/generated'
import { abilityText } from './cardModel'
import { shortName } from './commander'
import { durationWords } from './doing'
import { joinWords } from './eventText'
import { dungeonWords } from './standing'

/** Whether an effect helps the seat, hinders it, or neither. */
export type EffectTone = 'help' | 'hinder' | 'neutral'

/** The icon of an effect's chip, by kind. */
export type EffectIcon =
  | 'shield'
  | 'ban'
  | 'heart'
  | 'eye'
  | 'hand'
  | 'land'
  | 'emblem'
  | 'keyword'
  | 'spirit'
  | 'boss'
  | 'city'
  | 'dungeon'

/** One effect on a seat as its chip shows it. */
export interface EffectFacts {
  /** Unique among the seat's effects. */
  key: string
  icon: EffectIcon
  /** A few words on the chip: "Can't lose", "Hexproof". */
  label: string
  /** The hover detail: what the effect does, a sentence. */
  detail: string
  tone: EffectTone
  /** The colors of the seat's costs this round, each with the one it stands for, which the chip shows as pips. */
  colors?: readonly (readonly [Color, Color])[]
  /** An emblem's object, which the chip can show. */
  object?: ObjectId
  /** The names of the objects that bring the effect, which the detail ends with. */
  from?: readonly string[]
}

type Fixed = Exclude<
  PlayerEffect,
  | { LifeFloor: number }
  | { MaxHandSize: number }
  | { ExtraLandPlays: number }
  | { Keyword: string }
  | { CostColorsDrawn: [Color, Color][] }
>

const FIXED: Record<Fixed, Omit<EffectFacts, 'key' | 'detail'> & { detail: (owner: string) => string }> = {
  CantLose: { icon: 'shield', label: "Can't lose", tone: 'help', detail: (o) => `${o} can't lose the game.` },
  LifeSpared: {
    icon: 'shield',
    label: 'Lives at 0',
    tone: 'help',
    detail: (o) => `${o} doesn't lose the game for having 0 or less life.`,
  },
  CantWin: { icon: 'ban', label: "Can't win", tone: 'hinder', detail: (o) => `${o} can't win the game.` },
  CantCastSpells: {
    icon: 'ban',
    label: 'No spells',
    tone: 'hinder',
    detail: (o) => `${o} can't cast spells now.`,
  },
  CantGainLife: {
    icon: 'heart',
    label: 'No life gain',
    tone: 'hinder',
    detail: (o) => `${o} can't gain life.`,
  },
  CantLoseLife: {
    icon: 'heart',
    label: 'No life loss',
    tone: 'help',
    detail: (o) => `${o} can't lose life.`,
  },
  LifeCantChange: {
    icon: 'heart',
    label: 'Life fixed',
    tone: 'neutral',
    detail: (o) => `${o}'s life total can't change.`,
  },
  NoLifeLossFromDamage: {
    icon: 'heart',
    label: 'No damage loss',
    tone: 'help',
    detail: (o) => `Damage dealt to ${o} doesn't cause a loss of life.`,
  },
  CantDraw: { icon: 'ban', label: 'No draws', tone: 'hinder', detail: (o) => `${o} can't draw cards.` },
  SkipsDrawStep: {
    icon: 'ban',
    label: 'Skips draw',
    tone: 'hinder',
    detail: (o) => `${o} skips their draw step.`,
  },
  CantSearch: {
    icon: 'ban',
    label: 'No searches',
    tone: 'hinder',
    detail: (o) => `${o} can't search libraries.`,
  },
  SkipsExtraTurns: {
    icon: 'ban',
    label: 'No extra turns',
    tone: 'hinder',
    detail: (o) => `${o} skips each extra turn they would take.`,
  },
  NoMaxHandSize: {
    icon: 'hand',
    label: 'No hand limit',
    tone: 'help',
    detail: (o) => `${o} has no maximum hand size.`,
  },
  HandRevealed: {
    icon: 'eye',
    label: 'Hand revealed',
    tone: 'hinder',
    detail: (o) => `${o} plays with their hand revealed.`,
  },
  TopRevealed: {
    icon: 'eye',
    label: 'Top revealed',
    tone: 'neutral',
    detail: (o) => `${o} plays with the top card of their library revealed.`,
  },
  LooksAtTop: {
    icon: 'eye',
    label: 'Sees top card',
    tone: 'help',
    detail: (o) => `${o} may look at the top card of their library any time.`,
  },
  TopSeenByAnother: {
    icon: 'eye',
    label: 'Top card seen',
    tone: 'hinder',
    detail: (o) => `Another player may look at the top card of ${o}'s library any time.`,
  },
}

/** The facts of one rule on the seat `owner`. */
export function effectFacts(effect: PlayerEffect, owner: string): EffectFacts {
  if (typeof effect === 'string') {
    const fixed = FIXED[effect]
    return { key: effect, ...fixed, detail: fixed.detail(owner) }
  }
  if ('LifeFloor' in effect) {
    const floor = effect.LifeFloor
    return {
      key: 'LifeFloor',
      icon: 'heart',
      label: `Life ≥ ${floor}`,
      tone: 'help',
      detail: `Damage can't take ${owner}'s life total below ${floor}.`,
    }
  }
  if ('MaxHandSize' in effect) {
    const max = effect.MaxHandSize
    return {
      key: 'MaxHandSize',
      icon: 'hand',
      label: `Hand max ${max}`,
      tone: 'neutral',
      detail: `${owner}'s maximum hand size is ${max}.`,
    }
  }
  if ('ExtraLandPlays' in effect) {
    const more = effect.ExtraLandPlays
    return {
      key: 'ExtraLandPlays',
      icon: 'land',
      label: `+${more} ${more === 1 ? 'land' : 'lands'}`,
      tone: 'help',
      detail: `${owner} may play ${more} additional ${more === 1 ? 'land' : 'lands'} each turn.`,
    }
  }
  if ('CostColorsDrawn' in effect) return drawnFacts(effect.CostColorsDrawn, owner)
  const word = effect.Keyword
  return {
    key: `Keyword:${word}`,
    icon: 'keyword',
    label: word.replace(/^Protection from /, 'Pro '),
    tone: 'help',
    detail: `${owner} has ${word.toLowerCase()}.`,
  }
}

/** "Elspeth emblem" for "Elspeth, Knight-Errant Emblem"; a hero's relic or a phase keeps its name. */
function emblemName(name: string): string {
  if (name === '') return 'Emblem'
  const of = /^(.+) emblem$/i.exec(name)?.[1]
  return of === undefined ? name : `${shortName(of)} emblem`
}

/** The emblems in the seat's command zone, as chips that say their rules. */
export function emblemFacts(
  player: PlayerView,
  objects: Readonly<Record<ObjectId, ObjectView>>,
  owner: string,
): EffectFacts[] {
  return (player.command.cards ?? []).flatMap((id) => {
    const object = objects[id]
    if (object?.kind !== 'Emblem') return []
    const rules = [...object.abilities.map(abilityText), ...(object.token_rules ?? [])].join(' ')
    return [
      {
        key: `Emblem:${id}`,
        icon: 'emblem',
        label: emblemName(object.name),
        tone: 'neutral',
        detail: rules === '' ? `${owner} has an emblem.` : `${owner}'s emblem: ${rules}`,
        object: id,
      },
    ]
  })
}

/**
 * A campaign fight's seat states: a hero who became a Spirit, a boss's phase by round with the one still to come, and
 * the hero a seat of the boss's side eyes under the spotlight.
 */
export function campaignFacts(
  player: PlayerView,
  owner: string,
  nameOf: (seat: PlayerId) => string = (seat) => `Seat ${seat}`,
): EffectFacts[] {
  const facts: EffectFacts[] = []
  const phases = player.boss?.round_phases ?? []
  if (phases.length > 0) {
    const begun = phases.filter((phase) => phase.begun).length
    const next = phases[begun]
    facts.push({
      key: 'Boss',
      icon: 'boss',
      label: begun === 0 ? 'Before Phase 1' : `Phase ${begun} of ${phases.length}`,
      tone: 'neutral',
      detail:
        next === undefined
          ? `${owner} is in their last phase.`
          : `${owner} enters ${next.name} at the end of round ${next.round}.`,
    })
  }
  if (player.eyes !== undefined) {
    const hero = nameOf(player.eyes)
    facts.push({
      key: 'Eyes',
      icon: 'boss',
      label: `Eyes ${hero}`,
      tone: 'neutral',
      detail: `${owner} eyes ${hero}: the hero it presses next. Its attention moves on to the others once a hero has taken their share.`,
    })
  }
  if (player.spirit) {
    facts.push({
      key: 'Spirit',
      icon: 'spirit',
      label: 'Spirit',
      tone: 'neutral',
      detail: `${owner} fell and haunts the fight as a Spirit: enemies can't attack or target them, and they spend ectoplasm on haunt actions or save 5 to rise again. The party loses only if every hero falls.`,
    })
  }
  return facts
}

/** The key of the city's blessing among a seat's effects. */
export const BLESSING_KEY = 'CitysBlessing'

/** The name of a dungeon's room as a chip has room for it: "Throne" for "Throne of the Dead Three". */
function roomName(room: string): string {
  return room.length > 20 ? (room.split(' of ')[0] ?? room) : room
}

/** The city's blessing and the dungeon of a seat. */
export function designationFacts(player: PlayerView, owner: string): EffectFacts[] {
  const facts: EffectFacts[] = []
  if (player.citys_blessing === true)
    facts.push({
      key: BLESSING_KEY,
      icon: 'city',
      label: 'Blessing',
      tone: 'help',
      detail: `${owner} has the city's blessing for the rest of the game.`,
    })
  if (player.dungeon !== undefined)
    facts.push({
      key: 'Dungeon',
      icon: 'dungeon',
      label: roomName(player.dungeon.room),
      tone: 'neutral',
      detail: dungeonWords(owner, player.dungeon),
    })
  return facts
}

// What keeps a player from acting comes first: a row that is cut short still shows it.
const FIRST: readonly EffectTone[] = ['hinder', 'help', 'neutral']

/** The keys of the effects a tile has room to name, what stops the seat most first, then what stops the others. */
const NAMED: readonly string[] = [
  'CantCastSpells',
  'CantDraw',
  'CantGainLife',
  'SkipsDrawStep',
  'CantSearch',
  'CantWin',
  'HandRevealed',
  'SkipsExtraTurns',
  'TopSeenByAnother',
  'CantLose',
  'LifeSpared',
  'CantLoseLife',
  'LifeCantChange',
  'LifeFloor',
  'NoLifeLossFromDamage',
]

/** The effects in the order a tile names them: what hinders the seat most, what others run into (it can't lose, hexproof), then the rest as they stand. */
export function tileEffects(effects: readonly EffectFacts[]): EffectFacts[] {
  const rank = ({ key }: EffectFacts): number => {
    const at = NAMED.indexOf(key)
    return at >= 0 ? at : key.startsWith('Keyword:') ? NAMED.length : NAMED.length + 1
  }
  return [...effects].sort((a, b) => rank(a) - rank(b))
}

/** Every effect on the seat: the campaign states, the rules in force, those that hinder first, the designations, then the emblems. */
export function seatEffects(
  player: PlayerView,
  objects: Readonly<Record<ObjectId, ObjectView>>,
  owner: string,
  nameOf?: (seat: PlayerId) => string,
): EffectFacts[] {
  const rules = (player.effects ?? []).map((effect) =>
    sourcedFacts(effectFacts(effect, owner), effect, player, nameOf),
  )
  return [
    ...campaignFacts(player, owner, nameOf),
    ...rules.sort((a, b) => FIRST.indexOf(a.tone) - FIRST.indexOf(b.tone)),
    ...designationFacts(player, owner),
    ...emblemFacts(player, objects, owner),
  ]
}

/** The objects that bring `effect` to the seat (`PlayerView.sources`), each name once, in the server's order. */
export function effectSources(effect: PlayerEffect, player: PlayerView): string[] {
  const key = JSON.stringify(effect)
  const names = (player.sources ?? [])
    .filter((entry) => JSON.stringify(entry.effect) === key)
    .map((entry) => entry.source)
  return [...new Set(names)]
}

/** What the effects that `source` set on the players for a while do, in sentences, each once; their end stands beside them. */
export function lastingDetails(
  source: string,
  players: readonly PlayerView[],
  nameOf: (seat: PlayerId) => string,
): string[] {
  const lines = players.flatMap((player) =>
    (player.sources ?? [])
      .filter((entry) => entry.source === source && entry.duration !== undefined)
      .map((entry) => effectFacts(entry.effect, nameOf(player.seat)).detail.replace(/ now\.$/, '.')),
  )
  return together(
    [...new Set(lines)],
    players.map((player) => nameOf(player.seat)),
  )
}

/** Sentences that say the same of several players as one: "Bo can't cast spells. Cy can't cast spells." is "Bo and Cy can't cast spells." */
function together(lines: readonly string[], names: readonly string[]): string[] {
  const whom = new Map<string, string[]>()
  for (const line of lines) {
    const name = names.find((one) => line.startsWith(`${one} can't `))
    if (name === undefined) whom.set(line, [])
    else {
      const rest = line.slice(name.length)
      whom.set(rest, [...(whom.get(rest) ?? []), name])
    }
  }
  return [...whom].map(([rest, who]) => `${joinWords(who)}${rest}`)
}

// The detail ends with what brings the effect and until when, so the pod tells each change by its source.
function sourcedFacts(
  facts: EffectFacts,
  effect: PlayerEffect,
  player: PlayerView,
  nameOf: (seat: PlayerId) => string = (seat) => `Seat ${seat}`,
): EffectFacts {
  const from = effectSources(effect, player)
  if (from.length === 0) return facts
  const key = JSON.stringify(effect)
  const lasts = new Set(
    (player.sources ?? [])
      .filter((entry) => JSON.stringify(entry.effect) === key)
      .map((entry) =>
        entry.duration === undefined
          ? ''
          : `, ${durationWords(entry.duration, entry.by, { name: nameOf, viewer: null })}`,
      ),
  )
  const until = lasts.size === 1 ? ([...lasts][0] ?? '') : ''
  return { ...facts, from, detail: `${facts.detail} From ${joinWords(from)}${until}.` }
}

/**
 * A boss's effects less those the abilities bar over its side already shows: its phase and its emblems, which are its
 * rules.
 */
export function withoutBossBar(effects: readonly EffectFacts[]): EffectFacts[] {
  return effects.filter((effect) => effect.key !== 'Boss' && !effect.key.startsWith('Emblem:'))
}

/** The colors of the seat's costs this round under the Unmaker in words ("Costs: red is green"); the chip draws pips. */
function drawnFacts(colors: readonly (readonly [Color, Color])[], owner: string): EffectFacts {
  const words = colors.map(([from, to]) => `${from.toLowerCase()} is ${to.toLowerCase()}`).join(', ')
  return {
    key: 'CostColorsDrawn',
    icon: 'boss',
    label: `Costs: ${words}`,
    tone: 'hinder',
    detail: `This round ${owner}'s costs change color: ${words}. A symbol of the first color is paid with the second.`,
    colors,
  }
}
