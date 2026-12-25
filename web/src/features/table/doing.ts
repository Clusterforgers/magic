/**
 * What resolved abilities leave on a card, in words (pure): the value chosen for it, the cards it holds in exile, who may
 * play it from exile and until when, whose card a stolen one is, what a waiting trigger will do to it, and what it may
 * not do or gained, and what a copy was printed as. One list feeds the marks on the card, its spoken name and the preview, so they say the same.
 */
import type {
  Chosen,
  Color,
  LastingView,
  ModifierView,
  ObjectId,
  ObjectView,
  PlayerId,
  PlayableView,
} from '@/protocol/generated'
import { listWords, shortKeyword, untold } from './attachMarks'
import type { Attach } from './attachMarks'
import type { SeatNamer } from './names'

/** What a piece of state is about, in the order a card with little room keeps them. */
export const DOING_KINDS = [
  'restrict',
  'leaves',
  'owner',
  'playable',
  'holds',
  'chosen',
  'copy',
  'grant',
] as const

/** One of `DOING_KINDS`. */
export type DoingKind = (typeof DOING_KINDS)[number]

/** One piece of state of a card. */
export interface Doing {
  key: string
  kind: DoingKind
  /** The few words of the mark: "Elf", "Can't block", "Back to Bo", "Sacrifice". */
  label: string
  /** The label is a card's name, whose first words tell it. */
  title?: boolean
  /** The same in fewer, whole words for a small card: "No block"; the label where it is short. */
  brief?: string
  /** The fewest words, for a card too small for the others: "Truce", "Back". They stand without the sign. */
  least?: string
  /** The whole sentence for the preview and a screen reader: "Chosen creature type: Elf". */
  words: string
  /** The colors it names, drawn as pips. */
  colors?: readonly Color[]
  /** The player it names, drawn with their dot. */
  seat?: PlayerId
  /** It ends or happens soon: the mark carries a clock. */
  soon?: boolean
  /** The cards it names, for the board to point at. */
  ids?: readonly ObjectId[]
}

/** What the words need to know besides the card. */
export interface DoingContext {
  name: SeatNamer
  /** The seat that looks, addressed as "you"; null for a spectator. */
  viewer: PlayerId | null
  /** A card by its id, as the viewer sees it. */
  card: (id: ObjectId) => Pick<ObjectView, 'name'> | undefined
  /** The delayed triggers that name the card (`StateView.lasting`). */
  waits: readonly LastingView[]
}

/** The subject of a sentence: "You" or "Bo". */
const who = (seat: PlayerId, { name, viewer }: Pick<DoingContext, 'name' | 'viewer'>): string =>
  seat === viewer ? 'You' : name(seat)

/** The object of a sentence: "you" or "Bo". */
const whom = (seat: PlayerId, at: Pick<DoingContext, 'name' | 'viewer'>): string =>
  seat === at.viewer ? 'you' : at.name(seat)

/** A duration in the viewer's words: another player's "your next turn" is "Bo's next turn". */
export function durationWords(
  duration: string,
  by: PlayerId | undefined,
  at: Pick<DoingContext, 'name' | 'viewer'>,
): string {
  if (by === undefined || by === at.viewer) return duration
  const name = at.name(by)
  return duration
    .replace(/\byou control\b/g, `${name} controls`)
    .replace(/\byour\b/g, `${name}'s`)
    .replace(/\byou\b/g, name)
}

/** The parts of a modifier's effect: "+2/+2, Flying, Can't attack" at its commas, those inside a quoted ability left alone. */
export function effectParts(effect: string): string[] {
  const parts: string[] = []
  let part = ''
  let quoted = false
  for (const char of effect) {
    if (char === '“') quoted = true
    if (char === '”') quoted = false
    if (char === ',' && !quoted) {
      parts.push(part.trim())
      part = ''
    } else part += char
  }
  parts.push(part.trim())
  return parts.filter((text) => text !== '')
}

/** A modifier's effect with the players it ends with named: "Can't attack you", "Goaded by Bo". */
export function effectWords(modifier: ModifierView, at: Pick<DoingContext, 'name' | 'viewer'>): string {
  const players = modifier.players ?? []
  return players.length === 0
    ? modifier.effect
    : `${modifier.effect} ${listWords(players.map((seat) => whom(seat, at)))}`
}

/** Whether an attachment of `object` makes this change, which its tile in the preview says. */
function byAttachment(object: ObjectView, modifier: ModifierView): boolean {
  const sources = modifier.sources ?? []
  return sources.length > 0 && sources.every((id) => object.attachments?.includes(id) === true)
}

/** Whether the preview says `modifier` before it lists what changes the card: a tile or a line of `doingOf` does. */
export function isTold(object: ObjectView, modifier: ModifierView): boolean {
  if (byAttachment(object, modifier)) return true
  if (object.copy?.printed !== undefined && modifier.effect.startsWith('Copy of ')) return true
  const keywords = new Set((object.keywords ?? []).map((keyword) => keyword.toLowerCase()))
  const counted = / counter$/.test(modifier.source)
  return effectParts(modifier.effect).every(
    (part) =>
      restriction(part) !== null ||
      (part === 'Control changed' && object.owner !== object.controller) ||
      (!counted && keywords.has(part.toLowerCase()) && !quiet(part)),
  )
}

/** Whether every change that forbids `object` something is an attachment's. */
export const heldByAttachments = (object: ObjectView): boolean =>
  (object.modifiers ?? [])
    .filter((modifier) => effectParts(modifier.effect).some((part) => restriction(part) !== null))
    .every((modifier) => byAttachment(object, modifier))

/** The label of what a card may not do, or null for a change that forbids nothing. */
function restriction(part: string): string | null {
  if (/^Can't (attack|block)\b/.test(part)) return part
  if (part.startsWith('Goaded')) return 'Goaded'
  if (part.startsWith('Loses all abilities')) return 'No abilities'
  if (part === "Doesn't untap") return part
  const lost = /^Loses (?!an ability|all )(.+)$/.exec(part)?.[1]
  return lost === undefined ? null : `No ${lost.toLowerCase()}`
}

/** "Can't attack" and "Can't block" together are one label. */
function joined(labels: readonly string[]): string[] {
  const both = labels.includes("Can't attack") && labels.includes("Can't block")
  const kept = both ? labels.filter((label) => label !== "Can't block") : [...labels]
  return [
    ...new Set(kept.map((label) => (both && label === "Can't attack" ? "Can't attack or block" : label))),
  ]
}

const BRIEF: Readonly<Record<string, string>> = {
  "Can't attack": 'No attack',
  "Can't block": 'No block',
  "Can't attack or block": 'Pacified',
  "Can't attack you": "Can't hit you",
  "Can't be blocked": 'Evades',
  "Doesn't untap": 'No untap',
}

/** The one word that tells a restriction on the smallest card. */
const LEAST: Readonly<Record<string, string>> = { "Can't attack you": 'Truce', 'No abilities': 'Blank' }

const GOAD = ': it attacks each combat if able, and someone else if able'

/** The keywords that change what a creature can do in play; haste shows itself by the sick mark that is not there. */
const quiet = (keyword: string): boolean => keyword.toLowerCase() === 'haste'

function modified(object: ObjectView, at: DoingContext): Doing[] {
  const labels: string[] = []
  const words: string[] = []
  const granted: string[] = []
  const grantWords: string[] = []
  const ids: ObjectId[] = []
  const keywords = new Set((object.keywords ?? []).map((keyword) => keyword.toLowerCase()))
  const attached = new Set(object.attachments ?? [])
  for (const modifier of object.modifiers ?? []) {
    const lasts =
      modifier.duration === undefined ? '' : ` ${durationWords(modifier.duration, modifier.by, at)}`
    const from = ` (${modifier.source})`
    const parts = effectParts(effectWords(modifier, at))
    for (const part of parts) {
      const label = restriction(part)
      if (label !== null) {
        labels.push(label)
        words.push(`${part}${lasts}${from}${part.startsWith('Goaded') ? GOAD : ''}`)
        ids.push(...(modifier.sources ?? []))
        continue
      }
      // An attachment's own mark and a counter's chip say what they give.
      const told =
        / counter$/.test(modifier.source) || (modifier.sources ?? []).some((id) => attached.has(id))
      if (!told && keywords.has(part.toLowerCase()) && !quiet(part)) {
        granted.push(shortKeyword(part))
        grantWords.push(`Has ${part.toLowerCase()}${lasts}${from}`)
      }
    }
  }
  const out: Doing[] = []
  if (labels.length > 0) {
    const shown = joined(labels)
    out.push({
      key: `restrict:${shown.join('|')}`,
      kind: 'restrict',
      label: shown.join(', '),
      brief: shown.map((label) => BRIEF[label] ?? label).join(', '),
      ...(shown[0] !== undefined && LEAST[shown[0]] !== undefined ? { least: LEAST[shown[0]] } : {}),
      words: [...new Set(words)].join('. '),
      ids: [...new Set(ids)],
    })
  }
  if (granted.length > 0) {
    const shown = [...new Set(granted)]
    out.push({
      key: `grant:${shown.join('|')}`,
      kind: 'grant',
      label: shown.join(', '),
      words: [...new Set(grantWords)].join('. '),
    })
  }
  return out
}

const VERB = /\b(sacrifice|exile|destroy|return|discard|draw|transform)s?\b/i

/** What waiting triggers will do to the card: "Sacrifice", with the trigger's own words. */
function leaving({ waits }: DoingContext): Doing[] {
  return waits.map((entry, index) => {
    const verb = VERB.exec(entry.text ?? '')?.[1]
    const label =
      verb === undefined ? 'Waits' : `${verb.charAt(0).toUpperCase()}${verb.slice(1).toLowerCase()}`
    return {
      key: `leaves:${index}:${entry.source}:${label}`,
      kind: 'leaves' as const,
      label,
      words: `${(entry.text ?? 'Something waits to happen to it').replace(/\.$/, '')} (${entry.source})`,
      soon: true,
      ids: entry.id === undefined ? [] : [entry.id],
    }
  })
}

/** Whose card it is, when another player controls it, and until when. */
function owned(object: ObjectView, at: DoingContext): Doing[] {
  if (object.zone !== 'Battlefield' || object.owner === object.controller) return []
  const change = (object.modifiers ?? []).find((one) => effectParts(one.effect).includes('Control changed'))
  const until = change?.duration === undefined ? '' : ` ${durationWords(change.duration, change.by, at)}`
  const soon = /end of (turn|combat)/.test(change?.duration ?? '')
  const mine = object.owner === at.viewer
  const owner = at.name(object.owner)
  const from = change === undefined ? '' : ` (${change.source})`
  return [
    {
      key: `owner:${object.owner}:${soon ? 'soon' : ''}`,
      kind: 'owner',
      label: soon ? `Back to ${whom(object.owner, at)}` : mine ? 'Yours' : `${owner}'s`,
      // The clock before it says that it goes back.
      ...(soon ? { brief: mine ? 'Yours' : `${owner}'s`, least: 'Back' } : {}),
      words: `${mine ? 'Your' : `${owner}'s`} card, controlled by ${whom(object.controller, at)}${until}${from}`,
      seat: object.owner,
      ...(soon ? { soon } : {}),
    },
  ]
}

const SPECIAL = new Set(['Foretold', 'Plotted', 'Adventure'])

function played(play: PlayableView, at: DoingContext): Doing {
  const special = SPECIAL.has(play.source)
  const until = play.duration === undefined ? '' : ` ${durationWords(play.duration, play.by, at)}`
  const free = play.free === true ? ' without paying its mana cost' : ''
  const subject = who(play.player, at)
  return {
    key: `playable:${play.player}:${play.source}:${play.duration ?? ''}`,
    kind: 'playable',
    label: `${subject} may play`,
    words: `${subject} may play it${free}${until} (${special ? play.source.toLowerCase() : play.source})`,
    seat: play.player,
    soon: /end of turn/.test(play.duration ?? ''),
    ids: play.id === undefined ? [] : [play.id],
  }
}

/** The cards a permanent holds in exile. */
function held(object: ObjectView, at: DoingContext): Doing[] {
  const ids = object.exiled_with ?? []
  if (ids.length === 0) return []
  const names = ids.map((id) => {
    const name = at.card(id)?.name ?? ''
    return name === '' ? 'a face-down card' : name
  })
  const [first = ''] = names
  return [
    {
      key: `holds:${ids.join(',')}`,
      kind: 'holds',
      label: ids.length === 1 ? (first === 'a face-down card' ? '1 card' : first) : `${ids.length} cards`,
      title: ids.length === 1 && first !== 'a face-down card',
      words: `Exiled with it: ${listWords(names)}`,
      ids,
    },
  ]
}

const lower = (text: string): string => text.toLowerCase()

/** A chosen value in a mark's words and in a sentence. */
function chosenWords(
  chosen: Chosen,
  at: DoingContext,
): Pick<Doing, 'label' | 'words' | 'colors' | 'seat' | 'title'> {
  const said = (what: string, value: string, more: Partial<Doing> = {}) => ({
    label: value,
    words: `Chosen ${what}: ${value}`,
    ...more,
  })
  const players = (seats: readonly PlayerId[]): string => {
    const text = listWords(seats.map((seat) => whom(seat, at)))
    return text.charAt(0).toUpperCase() + text.slice(1)
  }
  if ('Color' in chosen) return said('color', chosen.Color, { colors: [chosen.Color] })
  if ('Colors' in chosen) return said('colors', listWords(chosen.Colors), { colors: chosen.Colors })
  if ('CreatureType' in chosen) return said('creature type', chosen.CreatureType)
  if ('ColorAndType' in chosen) {
    const [color, type] = chosen.ColorAndType
    return said('color and creature type', `${color} ${type}`, { colors: [color] })
  }
  if ('R6700PlaneswalkerType' in chosen) return said('planeswalker type', chosen.R6700PlaneswalkerType)
  if ('LandType' in chosen) return said('land type', chosen.LandType)
  if ('LandTypes' in chosen) return said('land types', listWords(chosen.LandTypes))
  if ('Player' in chosen) return said('player', players([chosen.Player]), { seat: chosen.Player })
  if ('Players' in chosen) return said('players', players(chosen.Players))
  if ('CardType' in chosen) return said('card type', chosen.CardType)
  if ('Name' in chosen) return said('card name', chosen.Name, { title: true })
  if ('Number' in chosen) return said('number', String(chosen.Number))
  if ('Word' in chosen) return said('option', chosen.Word)
  if ('Words' in chosen) return said('options', listWords(chosen.Words))
  if ('R111PlayerAndName' in chosen) {
    const [seat, name] = chosen.R111PlayerAndName
    return said('player and card name', `${players([seat])}, ${name}`, { seat })
  }
  if ('R111Names' in chosen) return said('card names', listWords(chosen.R111Names))
  if ('R115ColorAndPlayer' in chosen) {
    const [color, seat] = chosen.R115ColorAndPlayer
    return said('color and player', `${color}, ${players([seat])}`, { colors: [color], seat })
  }
  if ('R121NameAndType' in chosen) return said('card name and type', chosen.R121NameAndType.join(', '))
  return said('chapter', String(chosen.Chapter))
}

/** What was chosen for the card; a secret choice says only that there is one. */
function choices(object: ObjectView, at: DoingContext): Doing[] {
  const out: Doing[] = []
  if (object.chosen !== undefined) {
    const told = chosenWords(object.chosen, at)
    const secret = object.chosen_secretly === true
    out.push({
      key: `chosen:${told.label}`,
      kind: 'chosen',
      ...told,
      words: secret ? `${told.words}. Only you see it` : told.words,
    })
  } else if (object.chosen_secretly === true) {
    out.push({
      key: 'chosen:secret',
      kind: 'chosen',
      label: 'Secret',
      words: `${who(object.controller, at)} made a secret choice for it`,
    })
  }
  if (object.chosen_object !== undefined) {
    const name = at.card(object.chosen_object)?.name ?? ''
    const label = name === '' ? 'A card' : name
    out.push({
      key: `chosen:#${object.chosen_object}`,
      kind: 'chosen',
      label,
      title: true,
      words: `Chosen permanent: ${lower(label) === 'a card' ? 'a face-down card' : label}`,
      ids: [object.chosen_object],
    })
  }
  return out
}

/** What a copy is by its own print: "Was Clone". */
function printed(object: ObjectView): Doing[] {
  const name = object.copy?.printed
  if (name === undefined) return []
  return [
    {
      key: `copy:${name}`,
      kind: 'copy',
      label: `Was ${name}`,
      title: true,
      words: `Printed as ${name}: it is a copy now`,
    },
  ]
}

/** Everything resolved abilities left on `object`, what matters most first; empty for an ordinary card. */
export function doingOf(object: ObjectView, at: DoingContext): Doing[] {
  const all = [
    ...modified(object, at),
    ...leaving(at),
    ...owned(object, at),
    ...(object.playable ?? []).map((play) => played(play, at)),
    ...held(object, at),
    ...choices(object, at),
    ...printed(object),
  ]
  const rank = (one: Doing): number => DOING_KINDS.indexOf(one.kind)
  return all.sort((a, b) => rank(a) - rank(b))
}

/** The marks a card has room for: the first `lines`, and how many it leaves out. */
export function fitDoings(doings: readonly Doing[], lines: number): { shown: Doing[]; rest: Doing[] } {
  const room = Math.max(0, Math.floor(lines))
  return { shown: doings.slice(0, room), rest: doings.slice(room) }
}

/**
 * What a host's marks say, each thing once: where the marks of its attachments are `written` in words, a restriction that
 * only they bring is theirs to say; where they are a count, its own mark says it and the count leaves it out (`untold`).
 */
export function toldOnce(
  doings: readonly Doing[],
  carried: readonly Attach[],
  written: boolean,
): { doings: readonly Doing[]; attaches: readonly Attach[] } {
  const attached = new Set(carried.map((attach) => attach.id))
  const theirs = ({ kind, ids = [] }: Doing): boolean =>
    kind === 'restrict' && ids.length > 0 && ids.every((id) => attached.has(id))
  const left = written ? doings.filter((one) => !theirs(one)) : doings
  return {
    doings: left,
    attaches: untold(carried, {
      owner: left.some((one) => one.kind === 'owner'),
      restrictions: !written && left.some((one) => one.kind === 'restrict'),
    }),
  }
}

/**
 * What the group of equal permanents reads of this state (`group.ts`): two permanents that would wear different marks are
 * not equal. `waits` says a delayed trigger names the permanent.
 */
export function doingKey(
  object: Pick<ObjectView, 'chosen' | 'chosen_secretly' | 'chosen_object' | 'exiled_with' | 'modifiers'>,
  waits: boolean,
): unknown {
  const changes = (object.modifiers ?? []).flatMap((modifier) =>
    effectParts(modifier.effect).some((part) => restriction(part) !== null)
      ? [[modifier.effect, modifier.players ?? [], modifier.duration ?? null]]
      : [],
  )
  return [
    object.chosen ?? null,
    object.chosen_secretly === true,
    object.chosen_object ?? null,
    object.exiled_with ?? [],
    changes,
    waits,
  ]
}
