import type { Frame, Highlight, PipTone } from './cardModel'

/** How big a card face is drawn: compact for crowded tables, large for the preview. */
export type CardSize = 'compact' | 'normal' | 'medium' | 'large'

interface SizeClasses {
  /** Sets the box (`--card-w` by `--card-h`); every size keeps the 5:7 shape of a card. */
  vars: string
  name: string
  text: string
  pip: string
}

/** The smallest text on a card face, in rem (12 px): the box shrinks with the zone, the type never does. */
export const MIN_TEXT_REM = 0.75

/** The box and text classes of each card size. Whole class names, so Tailwind can see them. */
export const SIZE: Record<CardSize, SizeClasses> = {
  compact: {
    vars: '[--card-w:3.75rem] [--card-h:5.25rem]',
    name: 'text-xs',
    text: 'text-xs',
    pip: 'size-3.5 text-xs',
  },
  normal: {
    vars: '[--card-w:6rem] [--card-h:8.4rem]',
    name: 'text-xs',
    text: 'text-xs',
    pip: 'size-4 text-xs',
  },
  medium: {
    vars: '[--card-w:10rem] [--card-h:14rem]',
    name: 'text-sm',
    text: 'text-xs',
    pip: 'size-4 text-xs',
  },
  large: {
    vars: '[--card-w:15rem] [--card-h:21rem]',
    name: 'text-base',
    text: 'text-xs',
    pip: 'size-5 text-xs',
  },
}

/** The border and tint of each frame colour. */
export const FRAME: Record<Frame, string> = {
  white: 'border-border-strong bg-mana-white/25',
  blue: 'border-mana-blue bg-mana-blue/12',
  black: 'border-mana-black bg-mana-black/12',
  red: 'border-mana-red bg-mana-red/12',
  green: 'border-mana-green bg-mana-green/12',
  gold: 'border-mana-gold bg-mana-gold/15',
  colorless: 'border-mana-colorless bg-mana-colorless/12',
}

/** The fill of a mana symbol. */
export const PIP: Record<PipTone, string> = {
  white: 'bg-mana-white text-on-mana-white',
  blue: 'bg-mana-blue text-on-mana-blue',
  black: 'bg-mana-black text-on-mana-black',
  red: 'bg-mana-red text-on-mana-red',
  green: 'bg-mana-green text-on-mana-green',
  gold: 'bg-mana-gold text-on-mana-gold',
  colorless: 'bg-mana-colorless text-on-mana-colorless',
  generic: 'bg-muted text-foreground',
}

// A split symbol (hybrid) is a diagonal gradient with a hard edge in the middle: `from` is the upper left half and
// `to` the lower right one. Whole class names, so Tailwind can see them.
/** The upper left half of a split mana symbol. */
export const PIP_FROM: Record<PipTone, string> = {
  white: 'from-mana-white',
  blue: 'from-mana-blue',
  black: 'from-mana-black',
  red: 'from-mana-red',
  green: 'from-mana-green',
  gold: 'from-mana-gold',
  colorless: 'from-mana-colorless',
  generic: 'from-muted',
}

/** The lower right half of a split mana symbol. */
export const PIP_TO: Record<PipTone, string> = {
  white: 'to-mana-white',
  blue: 'to-mana-blue',
  black: 'to-mana-black',
  red: 'to-mana-red',
  green: 'to-mana-green',
  gold: 'to-mana-gold',
  colorless: 'to-mana-colorless',
  generic: 'to-muted',
}

/** The mark of the card the Commands panel acts on: a dashed outline in the chosen colour beside the solid rings of a prompt's marks. */
export const PICKED = 'outline-3 outline-dashed outline-offset-4 outline-selected'

/** The mark of a card a line of the preview's "Modified by" list points at: a solid outline in the primary colour around the card. */
export const SOURCE_LIT = 'outline-3 outline-offset-4 outline-primary'

/** A tap lays the face down and an untap stands it up in 150 ms where motion is welcome; at once otherwise. */
export const TAP_MOTION = 'motion-safe:transition-[height] motion-safe:duration-150 motion-safe:ease-out'

/**
 * How the decision layer's marks look on a card: what can be used glows in the primary colour, a chosen card turns to
 * the wider crimson ring, and the rest only loses a little colour, so a board never reads as switched off.
 */
export const HIGHLIGHT: Record<Highlight, string> = {
  legal:
    'ring-2 ring-primary ring-offset-1 ring-offset-background focus-visible:ring-offset-0 shadow-[0_0_12px_color-mix(in_oklch,var(--primary)_55%,transparent)]',
  selected: 'ring-4 ring-selected',
  dimmed: 'saturate-[0.8]',
}

/**
 * The legal mark of a hand card whose only play now is an ability (cycling while the spell is too dear): a dashed ring
 * in the primary colour with a softer glow, so it reads apart from a card to cast at a glance and still as available.
 */
export const ABILITY_ONLY =
  "shadow-[0_0_8px_color-mix(in_oklch,var(--primary)_35%,transparent)] after:pointer-events-none after:absolute after:-inset-0.5 after:z-10 after:rounded-[inherit] after:border-2 after:border-dashed after:border-primary after:content-['']"

/**
 * The keyboard's focus on a card: a solid outline in the colour of the text, outside every ring a prompt draws, so it
 * is not one more golden line and no mark that is an outline too takes its place. A legal card gives up the gap in its
 * ring for it: a lane has 5 px over its cards.
 */
export const FOCUS_RING =
  'focus-visible:outline-2 focus-visible:outline-offset-3 focus-visible:outline-foreground focus-visible:outline-solid'

/** A compact face narrower than this (px) has no room for a second line of name nor a wrapped row of marks. */
export const NARROW_PX = 76
