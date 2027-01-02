/**
 * The parts of the table that load right behind it (`laterParts.ts`), each drawn where it stands. The table asks for
 * them as it mounts and a page that opens on the table before that, so they are in before a player can press one.
 */
import { useEffect, useState } from 'react'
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
/** The Log tab. */
export const LOG = laterPart('LogPanel')
/** The Chat tab's lines and box. */
export const CHAT = laterPart('ChatBox')
/** The list of the Stack tab. */
export const STACK_LIST = laterPart('StackList')
/** What waits on the stack under what asks, beside a decision's detail. */
export const STACK_REST = laterPart('StackRest')
/** The choice between the abilities of a card. */
export const ABILITY_CHOOSER = laterPart('AbilityChooser')
/** The chat's bubbles and reactions over the table. */
export const TALK_LAYER = laterPart('TalkLayer')
/** The cards a player revealed, a die rolled and a coin flipped, over the boards. */
export const MOMENTS = laterPart('TableMoments')
/** The panel the Stops button opens. */
export const STOPS_BAR = laterPart('StopsBar')
/** The notice that spectators see your hand. */
export const WATCHED_NOTICE = laterPart('WatchedNotice')
/** The way back a step the whole table agrees to. */
export const GO_BACK = laterPart('GoBackControl')
/** The menu of a card's by-hand commands. */
export const MANUAL_MENU = laterPart('ManualMenuHost')
/** The band that says a boss's phase has begun. */
export const PHASE_BANNER = laterPart('PhaseBanner')
/** The card over the table as the viewer's hero falls. */
export const SPIRIT_MOMENT = laterPart('SpiritMoment')
/** The haunt actions of a fallen hero. */
export const SPIRIT_PANEL = laterPart('SpiritPanel')
/** The tour of a first table. */
export const TOUR = laterPart('TableTour')

/** What a batch brought the turn cues (`turn/feed.ts`), or null while the code that words it is on its way. */
export const feedNow = (): Parts['feedBetween'] | null => partsNow()?.feedBetween ?? null

/** The second chunk once it is in, for code that words something with it; the caller draws anew as it arrives. */
export function useParts(): Parts | null {
  const [parts, setParts] = useState(partsNow)
  useEffect(() => {
    if (parts !== null) return undefined
    let gone = false
    loadParts().then(
      (loaded) => {
        if (!gone) setParts(loaded)
      },
      () => undefined,
    )
    return () => {
      gone = true
    }
  }, [parts])
  return parts
}

/** Loads every part of the second chunk; a load that fails shows where the part is drawn. */
export function loadLater(): void {
  loadParts().catch(() => undefined)
}
