/**
 * The abilities a Priority prompt lets the viewer activate from the table: which permanents and cards of the hand, the
 * graveyard, the exile and the command zone carry one, what each is called, and the plays a card with several offers in a chooser.
 * Mana abilities the payment taps are never listed here: they stay the business of `PriorityOptions.mana_abilities` and are no play
 * (docs/ui-design.md); an announced one (a mana ability that also rolls a die or discards) is activated like any ability.
 */
import type {
  AbilityRef,
  ActivatedView,
  FaceOption,
  ManaOption,
  ObjectId,
  ObjectView,
  PaidEnd,
  PaidIgnore,
  R114PaidDo,
  PlayerId,
  PriorityAction,
  PriorityOptions,
} from '@/protocol/generated'
import { costText, powerToughness, typeLine } from '../cardModel'
import { whyLine } from '../whyWords'
import { givesOfOptions } from '../manaMade'
import { madeWords } from '../ManaMade'
import type { CardNote, CardNotes } from './marks'

/** One thing a click on a card can do, as a line of the chooser. */
export interface Play {
  /** Tells the plays of one card apart. */
  key: string
  /** The line: the keyword (`Equip {1}`) or the cost and the effect, as the card words them. */
  label: string
  /** The effect under a keyword's line. */
  detail?: string
  /** The spoken name. */
  words: string
  /** The play in a few words for a card's foot: the keyword with its mana (`Cycling {2}`), else what it costs. */
  cue?: string
  /** What the prompt answers when it is chosen. */
  action: PriorityAction
}

/** The plays of each card that has an ability to activate, in the order the offer lists them. */
export type Activations = ReadonlyMap<ObjectId, readonly Play[]>

const NONE: Activations = new Map()

const SPOKEN: Readonly<Record<string, string>> = {
  T: 'tap',
  Q: 'untap',
  W: 'white',
  U: 'blue',
  B: 'black',
  R: 'red',
  G: 'green',
  C: 'colorless',
  S: 'snow',
  E: 'energy',
  P: 'life',
}

/** Oracle wording read aloud: `{2}, {T}` is "2, tap", `{3}{B}` "3 black" and `{W/P}` "white or life". */
export function spoken(text: string): string {
  return text.replace(/\}\{/g, '} {').replace(/\{([^}]+)\}/g, (_all, symbol: string) =>
    symbol
      .split('/')
      .map((part) => SPOKEN[part] ?? part)
      .join(' or '),
  )
}

/** Tells the abilities of one card apart: their place on the card and where they come from. */
export const abilityKey = (ref: AbilityRef): string =>
  `ability-${ref.ability}-${JSON.stringify(ref.source ?? null)}`

const sameAbility = (a: AbilityRef, b: AbilityRef): boolean =>
  a.object === b.object &&
  a.ability === b.ability &&
  JSON.stringify(a.source ?? 'Printed') === JSON.stringify(b.source ?? 'Printed')

/**
 * Whether `seat` may activate abilities of `object` from where it lies: a permanent it controls, or a card of its own
 * hand (cycling, channel), graveyard, exile or command zone.
 */
function usable(object: ObjectView, seat: PlayerId): boolean {
  const { zone } = object
  if (zone === 'Battlefield') return object.controller === seat
  if (zone === 'Exile') return object.owner === seat
  if (typeof zone === 'object') {
    if ('Hand' in zone) return zone.Hand === seat
    if ('Graveyard' in zone) return zone.Graveyard === seat
    if ('Command' in zone) return zone.Command === seat
    // The top card of your own library, which a permission lets you plot (Fblthp, Lost on the Range).
    if ('Library' in zone) return zone.Library === seat
  }
  return false
}

/** The line of an ability the server has no words for. */
const NO_WORDS = 'Use an ability of this card'

/** The line and the effect of an ability in the card's words; what a press does where the server gave none, never its place. */
function wording(worded: ActivatedView | undefined): Pick<Play, 'label' | 'detail'> {
  if (worded === undefined) return { label: NO_WORDS }
  const full = worded.cost === '' ? worded.effect : `${worded.cost}: ${worded.effect}`
  if (worded.keyword !== undefined && worded.unworded === true) return { label: worded.keyword }
  if (worded.keyword !== undefined) return { label: worded.keyword, detail: full }
  return { label: full }
}

/** The mana symbols at the head of a cost, as written: `{1}{G}` of "{1}{G}, Discard this card". */
const manaOf = (cost: string): string => /^(\{[^}]+\})+/.exec(cost.trim())?.[0] ?? ''

/**
 * The ability in a few words for the foot of a card: its keyword line (`Plainscycling {2}`), the keyword with the mana
 * of its cost when the line has none, else "Ability" with that mana (`Ability {1}{G}` for a channel ability).
 */
export function abilityCue(worded: ActivatedView | undefined): string {
  const mana = worded === undefined ? '' : manaOf(worded.cost)
  const keyword = worded?.keyword
  if (keyword !== undefined && keyword !== '')
    return keyword.includes('{') ? keyword : `${keyword} ${mana}`.trim()
  return `Ability ${mana}`.trim()
}

/** The line of the ability `ref` of `object` in the card's words: "{T}: Add one mana of any color. Roll a d20." */
export function abilityLine(ref: AbilityRef, object: ObjectView | undefined): string {
  const worded = object?.activated?.find(
    (entry) => entry.ability !== undefined && sameAbility(entry.ability, ref),
  )
  return wording(worded).label
}

/** Tells the unlocking of a door of a Room apart from its other plays. */
export const unlockKey = (option: FaceOption): string => `unlock-${option.card}-${option.face}`

/** The line of a locked door the holder may unlock now (a special action for the door's mana cost, CR 709.5e). */
function unlockPlay(option: FaceOption): Play {
  return {
    key: unlockKey(option),
    label: `Unlock ${option.name}`,
    ...(option.cost === undefined ? {} : { detail: `Pay ${costText(option.cost)}` }),
    words: `Unlock ${option.name}`,
    action: { UnlockDoor: [option.card, option.face] },
  }
}

/** The line of an effect the holder may end by paying for it (a special action, CR 116.2c): "You may pay {W} to end this effect." */
function endPlay(option: PaidEnd): Play {
  const cost = costText(option.cost)
  return {
    key: `end-${option.effect}`,
    label: `Pay ${cost}: end the effect`,
    words: `Pay ${cost} to end the effect on this card`,
    action: { EndEffect: option.effect },
  }
}

/** The line of a source whose effects the holder may ignore until end of turn by paying (a special action): "Any player may pay {2} for that player to ignore this effect until end of turn." */
function ignorePlay(option: PaidIgnore): Play {
  // A price that takes more than mana ("Sacrifice a permanent") comes as words.
  if (option.words) {
    return {
      key: `ignore-${option.object}`,
      label: `${option.words}: ignore its effect this turn`,
      words: `${option.words} to ignore the effect of this card until end of turn`,
      action: { IgnoreEffect: option.object },
    }
  }
  const cost = costText(option.cost)
  return {
    key: `ignore-${option.object}`,
    label: `Pay ${cost}: ignore its effect this turn`,
    words: `Pay ${cost} to ignore the effect of this card until end of turn`,
    action: { IgnoreEffect: option.object },
  }
}

/** The line of a rule its holder may pay to do again and again (a special action, CR 116.2): "Until end of turn, you may pay {1} any time you could cast an instant. If you do, ..." */
function r114PayPlay(option: R114PaidDo, name: string): Play {
  const cost = costText(option.cost)
  return {
    key: `pay-to-do-${option.effect}`,
    label: `Pay ${cost}: ${name}'s effect`,
    words: `Pay ${cost} for the effect of ${name}`,
    action: { R114PayToDo: option.effect },
  }
}

/**
 * The cards of `seat` with something to do besides casting or playing them: each ability in `options.abilities` whose
 * card the seat may use it from, and each locked door of a Room of the seat that it may unlock now. A mana ability the
 * payment taps is left out (an announced one stays), and a spectator (no seat) has none.
 */
export function abilityPlays(
  options: PriorityOptions,
  objectsById: Readonly<Record<number, ObjectView>>,
  seat: PlayerId | null,
): Activations {
  const abilities = options.abilities ?? []
  const doors = options.unlockable ?? []
  const ends = options.endable ?? []
  const ignores = options.ignorable ?? []
  const payments = options.r114_payable ?? []
  const lands = (options.faces ?? []).filter((face) => face.land)
  const special = specialActions(options)
  if (
    seat === null ||
    [abilities, doors, ends, ignores, payments, lands, special].every((offer) => offer.length === 0)
  )
    return NONE
  const found = new Map<ObjectId, Play[]>()
  const add = (id: ObjectId, play: Play): void => {
    const list = found.get(id)
    if (list === undefined) found.set(id, [play])
    else list.push(play)
  }
  for (const ref of abilities) {
    const object = objectsById[ref.object]
    if (object === undefined || !usable(object, seat)) continue
    const worded = object.activated?.find(
      (entry) => entry.ability !== undefined && sameAbility(entry.ability, ref),
    )
    if (worded?.mana === true && worded.announced !== true) continue
    const { label, detail } = wording(worded)
    add(ref.object, {
      key: abilityKey(ref),
      label,
      words: label === NO_WORDS ? 'Activate an ability of this card' : `Activate ${spoken(label)}`,
      cue: abilityCue(worded),
      action: { Activate: ref },
      ...(detail === undefined ? {} : { detail }),
    })
  }
  for (const option of doors) {
    const object = objectsById[option.card]
    if (object !== undefined && object.zone === 'Battlefield' && object.controller === seat) {
      add(option.card, unlockPlay(option))
    }
  }
  for (const option of ends) {
    const object = objectsById[option.object]
    if (object !== undefined && object.zone === 'Battlefield') add(option.object, endPlay(option))
  }
  for (const option of ignores) {
    const object = objectsById[option.object]
    if (object !== undefined && object.zone === 'Battlefield') add(option.object, ignorePlay(option))
  }
  // The card whose spell began the rule lies wherever it went, most often in its owner's graveyard.
  for (const option of payments) {
    const object = objectsById[option.object]
    if (object !== undefined) add(option.object, r114PayPlay(option, object.name))
  }
  // The land side of a two-faced card; its front land is the card's own land play.
  for (const { card, face, name } of lands) {
    const object = objectsById[card]
    const own = face === 0 && options.playable_lands.includes(card)
    if (own || object === undefined || !usable(object, seat)) continue
    const words = `Play ${name}`
    add(card, {
      key: `land-${face}`,
      label: words,
      words,
      cue: words,
      action: { PlayLandFace: [card, face] },
    })
  }
  for (const [id, verb, action] of special) {
    const object = objectsById[id]
    if (object === undefined || !usable(object, seat)) continue
    const words = `${verb} ${object.name}`
    add(id, { key: `${verb.toLowerCase().replace(/ /g, '-')}-${id}`, label: words, words, cue: verb, action })
  }
  return found
}

type Special = [ObjectId, string, PriorityAction]

/** What a special action from the hand does, `cost` and `turns` read from the card's rules text where it is known. */
const SPECIAL_WORDS: Readonly<Record<string, (text: string) => { label: string; detail: string }>> = {
  Foretell: (text) => {
    const later = /^Foretell ((?:\{[^}]+\})+)/mu.exec(text)?.[1]
    return {
      label: 'Foretell {2}',
      detail: `Cast it later for ${later ?? 'less'}.`,
    }
  },
  Suspend: (text) => {
    const [, turns, cost] = /^Suspend (\d+)\u2014((?:\{[^}]+\})+)/mu.exec(text) ?? []
    const when = turns === '1' ? 'next turn' : `in ${turns ?? 'some'} turns`
    return {
      label: cost === undefined ? 'Suspend' : `Suspend ${cost}`,
      detail: `Cast it free ${when}.`,
    }
  },
  Plot: (text) => {
    const cost = /^Plot ((?:\{[^}]+\})+)/mu.exec(text)?.[1]
    return {
      label: cost === undefined ? 'Plot' : `Plot ${cost}`,
      detail: 'Cast it free on a later turn.',
    }
  },
  Station: () => ({
    label: 'Station',
    detail: 'Tap another creature: add counters equal to its power.',
  }),
}

/** The play with what it costs and does, where its own line says only a name ("Foretell"), from the card's rules text. */
export function toldPlay(play: Play, rulesText: string | null): Play {
  if (play.detail !== undefined) return play
  const cue = play.cue ?? ''
  const said = Object.hasOwn(SPECIAL_WORDS, cue) ? SPECIAL_WORDS[cue]?.(rulesText ?? '') : undefined
  return said === undefined ? play : { ...play, ...said }
}

/** The special actions of the offer as card, verb and the action it answers with. */
function specialActions(options: PriorityOptions): Special[] {
  return [
    ...(options.suspendable ?? []).map((id): Special => [id, 'Suspend', { Suspend: id }]),
    ...(options.foretellable ?? []).map((id): Special => [id, 'Foretell', { Foretell: id }]),
    ...(options.plottable ?? []).map((id): Special => [id, 'Plot', { Plot: id }]),
    ...(options.r120_discardable ?? []).map((id): Special => [id, 'Discard', { R120Discard: id }]),
    ...(options.turnable ?? []).map((id): Special => [id, 'Turn face up', { TurnFaceUp: id }]),
    // The faces of a castable card (an adventure, a split card's half) are asked by its cast.
    ...(options.faces ?? [])
      .filter((face) => face.prepared)
      .map((face): Special => [face.card, 'Cast prepared', { CastPrepared: face.card }]),
  ]
}

/**
 * What a card with plays is called to a screen reader: "Activate {T}: Draw a card" or "Unlock Grand Entryway", or the
 * count when several.
 */
export function activateWords(plays: readonly Play[]): string {
  const [only] = plays
  if (plays.length === 1 && only !== undefined) return only.words
  if (plays.every((play) => play.key.startsWith('unlock-'))) return `Unlock one of ${plays.length} doors`
  return plays.some((play) => play.key.startsWith('unlock-'))
    ? `Choose one of ${plays.length} plays`
    : `Activate one of ${plays.length} abilities`
}

/**
 * The note of every card with an ability to activate: the words a screen reader adds to its name, and the abilities
 * (`abilityKey`) the preview of the card marks as available now.
 */
export function activationNotes(activations: Activations): CardNotes {
  const notes = new Map<ObjectId, CardNote>()
  for (const [id, plays] of activations) {
    notes.set(id, { words: activateWords(plays), usable: plays.map((play) => play.key) })
  }
  return notes
}

const lowerFirst = (text: string): string => text.charAt(0).toLowerCase() + text.slice(1)

/**
 * The hand's notes (why a card cannot be played) with the activation notes laid over them. A hand card that cannot be
 * cast but has an ability to activate (cycling) is legal, so it keeps no hint on its foot; its preview and its spoken
 * name say what it can do and why it cannot be cast.
 */
export function mergeNotes(hand: CardNotes, activation: CardNotes): CardNotes {
  if (activation.size === 0) return hand
  const merged = new Map(hand)
  for (const [id, note] of activation) {
    const why = hand.get(id)
    merged.set(
      id,
      why === undefined
        ? note
        : {
            ...note,
            words: `${note.words}, not castable: ${why.words}`,
            ...(why.line === undefined
              ? {}
              : { line: `Not castable: ${why.line.endsWith('.') ? why.line : lowerFirst(why.line)}` }),
          },
    )
  }
  return merged
}

/** Whether the hand dock draws `object` for `seat`: a card of its hand, or its commander or top card at the dock's head. */
function inHandDock(object: ObjectView, seat: PlayerId): boolean {
  const { zone } = object
  if (typeof zone !== 'object') return false
  if ('Hand' in zone) return zone.Hand === seat
  if ('Command' in zone) return zone.Command === seat
  if ('Library' in zone) return zone.Library === seat
  return false
}

/**
 * The cue of each card of the hand dock that cannot be cast or played now but has a play of its own (cycling, channel,
 * ninjutsu, suspend): the play in a few words (`Cycling {2}`), or their count when several.
 */
export function abilityOnlyCues(
  activations: Activations,
  options: PriorityOptions,
  objectsById: Readonly<Record<number, ObjectView>>,
  seat: PlayerId | null,
): ReadonlyMap<ObjectId, string> {
  const cues = new Map<ObjectId, string>()
  if (seat === null) return cues
  for (const [id, plays] of activations) {
    const object = objectsById[id]
    const [only] = plays
    if (object === undefined || only === undefined || !inHandDock(object, seat)) continue
    if (options.castable.includes(id) || options.playable_lands.includes(id)) continue
    cues.set(id, plays.length === 1 ? (only.cue ?? only.label) : `${plays.length} abilities`)
  }
  return cues
}

/** `notes` with each cue of `cues` on its card (`CardNote.ability`); a card without a note gets one of the cue alone. */
export function withAbilityCues(notes: CardNotes, cues: ReadonlyMap<ObjectId, string>): CardNotes {
  if (cues.size === 0) return notes
  const out = new Map(notes)
  for (const [id, ability] of cues) {
    const note = notes.get(id)
    out.set(id, { ...(note ?? { words: ability }), ability })
  }
  return out
}

/** From this number on an option is a variant the engine made of a printed one (`STRIDE` in `mana_bonus.rs`). */
const VARIANT_FROM = 1 << 14

/**
 * The mana of `option` in words, told apart by its number on the card where two of `all` say the same ("red (ability 2)").
 * A variant's number is one no player can count to (`VARIANT_FROM` on): it is told by its place in `all`.
 */
export function manaWords(option: ManaOption, all: readonly ManaOption[]): string {
  const wordsOf = (one: ManaOption): string =>
    madeWords({ ...givesOfOptions([one]), cost: [], sacrifice: false })
  const words = wordsOf(option)
  if (all.filter((other) => wordsOf(other) === words).length < 2) return words
  const { ability } = option.source
  const place = ability < VARIANT_FROM ? ability : all.findIndex((other) => other.source.ability === ability)
  return `${words} (ability ${place + 1})`
}

/** The line of one mana ability in a chooser: the mana it adds. */
function manaPlay(option: ManaOption, all: readonly ManaOption[]): Play {
  const label = manaWords(option, all)
  const exiling = option.exile === true ? ', exiling it' : ''
  return {
    key: `mana-${option.source.ability}`,
    label: `Add ${label} mana${exiling}`,
    words: `Add ${label} mana${exiling}`,
    action: { ActivateMana: option.source },
  }
}

/** What casting a card costs and makes, under its line in a chooser: "{5}{W}{W} · Artifact Creature — Angel 5/7". */
export function castDetail(object: ObjectView): string | undefined {
  const cost = object.cost_now ?? object.mana_cost
  const paid = cost === null || cost.length === 0 ? undefined : costText(cost)
  const body = powerToughness(object)
  const what = [typeLine(object), body].filter((part) => part !== null && part !== '').join(' ')
  const parts = [paid, what].filter((part): part is string => part !== undefined && part !== '')
  return parts.length === 0 ? undefined : parts.join(' · ')
}

/**
 * Everything a click on card `id` could do, in the order of the chooser: play the land or cast the spell (its cost and
 * type under it, when `object` is given), activate an ability, tap for mana. A land wins over a spell when the card is
 * offered as both, as a click always played it.
 */
export function playsOf(
  id: ObjectId,
  name: string,
  options: PriorityOptions,
  abilities: Activations,
  mana: readonly ManaOption[],
  object?: ObjectView,
): readonly Play[] {
  const cast = object === undefined ? undefined : castDetail(object)
  const first: Play[] = options.playable_lands.includes(id)
    ? [{ key: 'land', label: `Play ${name}`, words: `Play ${name}`, action: { PlayLand: id } }]
    : options.castable.includes(id)
      ? [
          {
            key: 'cast',
            label: `Cast ${name}`,
            words: `Cast ${name}`,
            action: { CastSpell: id },
            ...(cast === undefined ? {} : { detail: cast }),
          },
        ]
      : []
  return [...first, ...(abilities.get(id) ?? []), ...mana.map((option) => manaPlay(option, mana))]
}

/** A cast or an ability of a card that cannot be used now: its line, as a play's, and why, for a disabled line of the chooser. */
export interface Blocked {
  key: string
  label: string
  line: string
}

/**
 * What `id` cannot do now beside its plays, each with its reason in words: its cast (`PriorityOptions.unplayable`), then
 * its abilities (`PriorityOptions.inactive`).
 */
export function blockedPlays(
  id: ObjectId,
  options: PriorityOptions,
  objectsById: Readonly<Record<number, ObjectView>>,
): Blocked[] {
  const object = objectsById[id]
  if (object === undefined) return []
  const uncast = (options.unplayable ?? [])
    .filter((entry) => entry.card === id)
    .map((entry) => ({
      key: 'cast',
      label: `${object.types.includes('Land') ? 'Play' : 'Cast'} ${object.name}`,
      line: whyLine(
        { name: object.name, rulesText: object.rules_text, doing: 'cast' },
        entry.reason,
        entry.why,
      ),
    }))
  const inactive = (options.inactive ?? [])
    .filter((entry) => entry.ability.object === id)
    .map((entry) => {
      const worded = object.activated?.find(
        (view) => view.ability !== undefined && sameAbility(view.ability, entry.ability),
      )
      return {
        key: abilityKey(entry.ability),
        label: wording(worded).label,
        line: whyLine(
          { name: object.name, rulesText: object.rules_text, doing: 'activate' },
          entry.reason,
          entry.why,
        ),
      }
    })
  return [...uncast, ...inactive]
}

/**
 * What activating the ability `ref` of `object` is called while it is paid for: the keyword that adds it without its
 * cost ("Plainscycling", "Equip", "Basic landcycling"), or undefined for an ability no keyword adds.
 */
export function keywordDoing(ref: AbilityRef, object: ObjectView | undefined): string | undefined {
  const worded = object?.activated?.find(
    (entry) => entry.ability !== undefined && sameAbility(entry.ability, ref),
  )
  const keyword = worded?.keyword?.split(/ (?=[{—\d+−X])/)[0]?.trim()
  return keyword === undefined || keyword === '' ? undefined : keyword
}
