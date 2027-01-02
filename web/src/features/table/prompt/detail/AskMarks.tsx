import { memo, useMemo } from 'react'
import type { ObjectId } from '@/protocol/generated'
import { useBoardBadges } from './boardBadges'
import type { BadgeTone, BoardBadge } from './boardBadges'
import { useAsker } from './useAsker'
import { usePlay } from '@/features/game/gameContext'
import { usePreviewTarget } from '../../preview'
import { stackLights } from '../../stackHover'
import { useStackEntries } from '../../useStackEntries'

/** The colour of a tone and of the words on it; `line` is its ring where the colour itself is too pale for a line. */
const TONE: Record<BadgeTone, { edge: string; ink: string; line?: string }> = {
  ask: { edge: 'var(--turn-you)', ink: 'var(--on-turn-you)', line: 'var(--turn-you-edge)' },
  cause: { edge: 'var(--success)', ink: 'var(--surface)' },
  placed: { edge: 'var(--selected)', ink: 'var(--on-selected)' },
  done: { edge: 'var(--success)', ink: 'var(--surface)' },
  proposed: { edge: 'var(--primary)', ink: 'var(--primary-foreground)' },
  pays: { edge: 'var(--primary)', ink: 'var(--primary-foreground)' },
}

/** A table card by id: the board's and the hand's cards carry `data-size`, a stack chip does not. */
const card = (id: ObjectId): string => `[data-slot='table-grid'] button[data-object-id='${id}'][data-size]`

/** The ring a card wears already (`HIGHLIGHT`), in the parts a Tailwind ring is made of. */
const OWN_RING = 'var(--tw-ring-offset-shadow,0 0 #0000),var(--tw-ring-shadow,0 0 #0000)'

/** Words safe inside a CSS string. */
const quoted = (words: string): string => `'${words.replace(/[\\']/g, '').replace(/[\n\r]/g, ' ')}'`

/** The box a card's lower right corner holds: its power and toughness, or its loyalty or defense. */
const CORNER = ":has([data-slot='card-pt'],[data-slot='card-loyalty'],[data-slot='card-defense'])"

/** The width of a card, in rem, from which `label` fits beside the box in its corner: 0.45 rem a letter and the two boxes' own. */
const besideFrom = (label: string): number => 3.25 + 0.45 * label.length

/**
 * The style rules of one badge: a ring in its tone and its word in the card's lower left corner, where no board edge
 * cuts it. On a card too narrow for the word beside its numbers the word stands above them.
 */
function badgeRules({ id, label, tone }: BoardBadge): string {
  const { edge, ink, line = edge } = TONE[tone]
  // The glow keeps the card's own ring: one `box-shadow` takes the place of another, and the asker may be legal too.
  const glow =
    tone === 'ask'
      ? `box-shadow:${OWN_RING},0 0 0 5px color-mix(in oklch,${edge} 32%,transparent),0 0 22px color-mix(in oklch,${edge} 55%,transparent);`
      : ''
  // A source a proposed payment taps: a dashed edge and turned a little, as a tapped card leans, smaller so that no
  // board edge cuts it. Its badge says what it makes, in the place of the symbol.
  const style = tone === 'proposed' ? 'dashed' : 'solid'
  const turn = tone === 'proposed' ? 'rotate:-4deg;scale:0.94;' : ''
  // What can pay keeps the ring of what can be chosen and has the word alone.
  const ring =
    tone === 'pays'
      ? ''
      : `${card(id)}{overflow:visible;z-index:3;${turn}${glow}}` +
        // The keyboard's focus is an outline too, and wins; a ring of the card stays in view inside this one.
        `${card(id)}:not(:focus-visible){outline:2.5px ${style} ${line};outline-offset:1px}` +
        `${card(id)}:is([data-highlight='legal'],[data-highlight='selected']):not(:focus-visible){outline-offset:4px}`
  return (
    ring +
    `${card(id)}::after{content:${quoted(label)};position:absolute;bottom:0.1875rem;left:0.1875rem;z-index:4;max-width:calc(100% - 0.375rem);overflow:hidden;text-overflow:ellipsis;` +
    `padding:0 0.5rem;border-radius:999px;background:${edge};color:${ink};font-weight:700;font-size:0.75rem;line-height:1rem;` +
    `white-space:nowrap;pointer-events:none;box-shadow:0 1px 3px oklch(0 0 0/.4)}` +
    `${card(id)}${CORNER}::after{bottom:clamp(0.1875rem,(${besideFrom(label)}rem - var(--card-w)) * 99,1.5rem)}` +
    // A land that makes one mana has no symbol there: its type line ends above the badge all the same.
    (tone === 'proposed'
      ? `${card(id)} [data-slot='mana-strip']{visibility:hidden}${card(id)} [data-slot='card-foot']{min-height:1.25rem}`
      : '')
  )
}

/** The rule of the card a chip or row points at: a stronger ring that pulses unless motion is reduced. */
function litRules(id: ObjectId): string {
  return (
    `${card(id)}{outline:3px solid var(--turn-you-edge);outline-offset:2px;z-index:3;` +
    `box-shadow:${OWN_RING},0 0 0 7px color-mix(in oklch,var(--turn-you) 40%,transparent),0 0 28px var(--turn-you)}` +
    `@media (prefers-reduced-motion:no-preference){${card(id)}{animation:ask-lit 900ms var(--ease-out) infinite alternate}}` +
    `@keyframes ask-lit{from{outline-offset:1px}to{outline-offset:4px}}`
  )
}

/**
 * Lights the cards a decision is about, as style rules by object id, so no card redraws: the asking card glows with an
 * "asking" badge, what triggered it has "just entered" (or "cause"), a prompt's own badges (the numbers of triggers
 * being ordered) and the card a hovered chip or row points at. Decoration: the band and the column say the same in words.
 */
export const AskMarks = memo(function AskMarks() {
  const asker = useAsker()
  const { badges, lit } = useBoardBadges()
  const shown = usePreviewTarget()?.id ?? null
  const entries = useStackEntries()
  const objectsById = usePlay((state) => state.objectsById)
  const css = useMemo(() => {
    const all: BoardBadge[] = []
    const taken = new Set<ObjectId>()
    const add = (badge: BoardBadge): void => {
      if (taken.has(badge.id)) return
      taken.add(badge.id)
      all.push(badge)
    }
    for (const badge of badges) add(badge)
    if (asker?.board !== undefined) add({ id: asker.board, label: 'asking', tone: 'ask' })
    if (asker?.cause !== undefined) {
      add({
        id: asker.cause.object,
        label: asker.cause.entered === true ? 'just entered' : 'cause',
        tone: 'cause',
      })
    }
    // A pointed stack item lights its source and its targets too (`stackHover.ts`), in every decision and none.
    const pointed = new Set([...(lit === null ? [] : [lit]), ...stackLights(shown, objectsById, entries)])
    return all.map(badgeRules).join('') + [...pointed].map(litRules).join('')
  }, [asker, badges, lit, shown, objectsById, entries])
  if (css === '') return null
  return <style data-slot="ask-marks">{css}</style>
})
