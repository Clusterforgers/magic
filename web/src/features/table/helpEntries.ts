/** What the help of the table offers, for the help button and, on a phone somebody watches, the table menu. */
import { BookOpenIcon, RouteIcon, TagsIcon } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { anchor } from '@/features/learn/anchors'
import { showLexicon } from './lexicon/lexiconStore'
import { startTour } from './tour/tourStore'

/** One entry of the help. */
export interface HelpEntry {
  label: string
  Icon: LucideIcon
  open: () => void
  /** The mark the coach finds it by. */
  mark?: ReturnType<typeof anchor>
}

/** The signs on the cards (opened by `showSigns`), the rules lexicon and the table tour. */
export const helpEntries = (showSigns: () => void): readonly HelpEntry[] => [
  { label: 'Signs on the cards', Icon: TagsIcon, open: showSigns },
  { label: 'Rules lexicon', Icon: BookOpenIcon, open: () => showLexicon(), mark: anchor('help.lexicon') },
  { label: 'Table tour', Icon: RouteIcon, open: startTour },
]
