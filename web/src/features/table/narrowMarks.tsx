/** The marks of a narrow compact face (`NARROW_PX`): an icon or a glyph of a few characters that reads whole, the words kept for a screen reader and the tooltip. */
import {
  ArrowLeftRight,
  BatteryLow,
  BrickWall,
  CheckCheck,
  CircleDot,
  Cog,
  Coins,
  Copy,
  Crosshair,
  EyeOff,
  Ghost,
  Heart,
  HeartCrack,
  Hourglass,
  Info,
  Layers,
  LogIn,
  Paperclip,
  Repeat,
  RotateCw,
  ScanSearch,
  Shield,
  Skull,
  Sparkles,
  Swords,
  TrendingUp,
  UserRoundCheck,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import type { StatusChip } from './cardModel'
import { glyphPx } from './markLayout'
import { PAYS_COST_BADGE, TARGETED_BADGE } from './prompt/costTarget'

/** A mark drawn short: an icon, a glyph of at most `GLYPH_MAX` characters, or both; `words` says it in full. */
export interface Glyph {
  icon: LucideIcon | null
  text: string
  words: string
}

/** The longest glyph text a narrow mark writes ("+99+" at most): it reads whole beside an icon on a 60 px face. */
export const GLYPH_MAX = 4

const STATUS_ICON: Partial<Record<string, LucideIcon>> = {
  Tapped: RotateCw,
  Sick: Hourglass,
  Attacking: Swords,
  Blocked: BrickWall,
  Blocking: Shield,
  'Face down': EyeOff,
  'Back face': Repeat,
  Copy: Copy,
  'Phased out': Ghost,
  Exerted: BatteryLow,
  Prepared: Sparkles,
  Suspected: ScanSearch,
  Solved: CheckCheck,
}

// What came in, grew or changed hands since your last turn, for a card too small for the word.
const NEWS_ICON = { New: LogIn, Grew: TrendingUp, Taken: ArrowLeftRight } as const

/** The icon of a news label, "Taken" or "2 taken" of a pile. */
export function newsIcon(label: string): LucideIcon {
  if (/taken$/i.test(label)) return NEWS_ICON.Taken
  return /grew$/i.test(label) ? NEWS_ICON.Grew : NEWS_ICON.New
}

// A count past 99 writes "99+", so a glyph keeps to `GLYPH_MAX` characters.
function countText(count: number): string {
  return count > 99 ? '99+' : String(count)
}

/** A status chip as a glyph: its icon, plus the number of a damage, merged, level or sprocket chip. */
export function statusGlyph(chip: StatusChip, room = Infinity, fontPx = 0): Glyph {
  const words = chip.label === 'Sick' ? 'Summoning sick' : chip.label
  const damage = /^(\d+) dmg$/.exec(chip.label)
  if (damage !== null)
    return { icon: HeartCrack, text: countText(Number(damage[1])), words: `${damage[1]} damage` }
  const merged = /^Merged ×(\d+)$/.exec(chip.label)
  if (merged !== null) return { icon: Layers, text: countText(Number(merged[1])), words }
  const level = /^Level (\d+)$/.exec(chip.label)
  if (level !== null) return { icon: null, text: `L${countText(Number(level[1]))}`, words }
  const sprocket = /^Sprocket (\d)$/.exec(chip.label)?.[1]
  if (sprocket !== undefined) return { icon: Cog, text: sprocket, words: `On sprocket ${sprocket}` }
  // A short word that says itself needs no sign to learn, unless it has no room.
  if (chip.kind === 'news') {
    const word = { icon: null, text: chip.label, words: `${chip.label} since your last turn` }
    return signPx(word, fontPx) <= room ? word : { ...word, icon: newsIcon(chip.label), text: '' }
  }
  return { icon: STATUS_ICON[chip.label] ?? CircleDot, text: '', words }
}

// The rank of a mark the stat row of a short turned face draws: lower first.
function turnedRank(chip: StatusChip): number | null {
  if (chip.label === 'Attacking' || chip.label === 'Blocking') return 0
  if (chip.label === 'Blocked') return 1
  if (chip.kind === 'damage') return 2
  if (chip.kind === 'sick') return 3
  if (chip.kind === 'tapped') return 4
  return null
}

/** The states as the lowest face on its side draws them beside its number: "Tapped" last, which lying down says too. */
export function lowMarks(chips: readonly StatusChip[]): StatusChip[] {
  const rank = (chip: StatusChip): number => (chip.kind === 'tapped' ? 5 : (turnedRank(chip) ?? 4))
  return [...chips].sort((a, b) => rank(a) - rank(b))
}

/**
 * The marks a compact turned face too short for its art row draws beside its stat box, most important first:
 * Attacking or Blocking, Blocked, damage, Sick, Tapped. The row shows as many as fit whole, in this order.
 */
export function turnedMarks(chips: readonly StatusChip[]): StatusChip[] {
  return chips
    .flatMap((chip) => {
      const rank = turnedRank(chip)
      return rank === null ? [] : [{ chip, rank }]
    })
    .sort((a, b) => a.rank - b.rank)
    .map(({ chip }) => chip)
}

/** A link of the face (what it is on, who protects it) as an icon; the names stay in its words. */
export function linkGlyph(kind: 'host' | 'protector', name: string): Glyph {
  return kind === 'host'
    ? { icon: Paperclip, text: '', words: `On ${name}` }
    : { icon: UserRoundCheck, text: '', words: `Protected by ${name}` }
}

const MUST_ICON: Partial<Record<string, LucideIcon>> = {
  'Must attack': Swords,
  'Must block': Shield,
  'Must be blocked': BrickWall,
}

/** The notes of a cost that takes a target of its own spell or ability (`costTarget.ts`), drawn as their icon alone. */
const CLASH_ICON: Partial<Record<string, LucideIcon>> = {
  [TARGETED_BADGE]: Crosshair,
  [PAYS_COST_BADGE]: Coins,
}

/**
 * The corner label a prompt writes on a card ("Pay {2}", "Needs 2 more", "At Ana") as a glyph: an icon, plus the cost,
 * the count or the label itself while it fits `GLYPH_MAX`; the label is its words.
 */
export function noteGlyph(label: string): Glyph {
  const short = (text: string): string => (text.length <= GLYPH_MAX ? text : '')
  const must = MUST_ICON[label]
  if (must !== undefined) return { icon: must, text: '!', words: label }
  const clash = CLASH_ICON[label]
  if (clash !== undefined) return { icon: clash, text: '', words: label }
  const more = /^Needs (\d+) more$/.exec(label)
  if (more !== null) return { icon: Shield, text: `+${countText(Number(more[1]))}`, words: label }
  const least = /^Needs (\d+)\+ blockers$/.exec(label)
  if (least !== null) return { icon: Shield, text: `${countText(Number(least[1]))}+`, words: label }
  const life = /^Pay (\d+) life$/.exec(label)
  if (life !== null) return { icon: Heart, text: countText(Number(life[1])), words: label }
  const pay = /^Pay (.+)$/.exec(label)
  if (pay !== null) return { icon: Coins, text: short(pay[1] ?? ''), words: label }
  const share = /^(\d+) · dies$/.exec(label)
  if (share !== null) return { icon: Skull, text: countText(Number(share[1])), words: label }
  const text = short(label)
  return { icon: text === '' ? Info : null, text, words: label }
}

/** The width in px of `GlyphMark` at a text size: its padding, its icon and its text. */
export function signPx({ icon, text }: Glyph, fontPx: number): number {
  return 4 + (icon === null ? 0 : 10) + (icon === null || text === '' ? 0 : 1) + (glyphPx(text) * fontPx) / 11
}

interface GlyphMarkProps {
  glyph: Glyph
  /** The mark's `data-slot`, as the wide face names it. */
  slot: string
  /** The look of the mark: the same background and border as its wide form. */
  className: string
  tone?: string | undefined
  /** Drawn for the eye only, its words said elsewhere: no screen-reader text. */
  quiet?: boolean
}

/** A narrow mark: never shrinks nor cuts, its words in a tooltip and for a screen reader. */
export function GlyphMark({ glyph, slot, className, tone, quiet = false }: GlyphMarkProps) {
  const Icon = glyph.icon
  return (
    <span
      data-slot={slot}
      data-tone={tone}
      data-glyph
      title={glyph.words}
      className={cn(
        'inline-flex h-4 shrink-0 items-center gap-px rounded-sm px-0.5 leading-none whitespace-nowrap',
        className,
      )}
    >
      {Icon === null ? null : <Icon aria-hidden="true" className="size-2.5 shrink-0" />}
      {glyph.text === '' ? null : <span aria-hidden="true">{glyph.text}</span>}
      {quiet ? null : <span className="sr-only">{glyph.words}</span>}
    </span>
  )
}
