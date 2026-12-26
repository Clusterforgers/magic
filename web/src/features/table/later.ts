/**
 * The parts of the table that load right behind it (`laterParts.ts`), each drawn where it stands. The table asks for
 * them as it mounts and a page that opens on the table before that, so they are in before a player can press one.
 */
import type { ComponentType } from 'react'
import { lazyPart } from './lazyPart'
import type { LazyPart } from './lazyPart'
import { loadParts, partsNow } from './laterCode'

type Parts = typeof import('./laterParts')
/** The name of a part of the second chunk. */
export type PartName = keyof Parts
/** What the part `N` is given. */
type Given<N extends PartName> = Parts[N] extends (props: infer P extends object) => unknown ? P : object

/** The part `name` of the second chunk. */
export function laterPart<N extends PartName>(name: N): LazyPart<Given<N>> {
  type Body = ComponentType<Given<N>>
  return lazyPart<Given<N>>(
    () => loadParts().then((parts) => parts[name] as Body),
    () => (partsNow()?.[name] ?? null) as Body | null,
  )
}

/** The card preview. */
export const CARD_PREVIEW = laterPart('CardPreview')
/** The attack lines and stack arrows over the boards. */
export const COMBAT_OVERLAY = laterPart('CombatOverlay')
/** A text with its keyword words explained. */
export const KEYWORDS = laterPart('KeywordText')
/** The rules lexicon. */
export const LEXICON = laterPart('LexiconDialog')
/** The Commands tab. */
export const COMMANDS = laterPart('CommandsPanel')
/** The chat's bubbles and reactions over the table. */
export const TALK_LAYER = laterPart('TalkLayer')
/** The cards a player revealed, a die rolled and a coin flipped, over the boards. */
export const MOMENTS = laterPart('TableMoments')
/** The panel the Stops button opens. */
export const STOPS_BAR = laterPart('StopsBar')
/** The notice that spectators see your hand. */
export const WATCHED_NOTICE = laterPart('WatchedNotice')
/** The menu of a card's by-hand commands. */
export const MANUAL_MENU = laterPart('ManualMenuHost')
/** The tour of a first table. */
export const TOUR = laterPart('TableTour')

/** Loads every part of the second chunk; a load that fails shows where the part is drawn. */
export function loadLater(): void {
  loadParts().catch(() => undefined)
}
