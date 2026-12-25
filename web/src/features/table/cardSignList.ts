/** What each sign on a card says in plain words, for the key in the help menu (`CardSigns`). */
import { BookDashed, BookOpenCheck, Crown, Hand, HeartCrack, Layers, Link as LinkIcon } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { statusGlyph } from './narrowMarks'

/** A sign: its icon or its text, and what it says in plain words. */
export interface Sign {
  icon?: LucideIcon | undefined
  text?: string
  tone?: string
  means: string
}

const status = (label: string, means: string): Sign => ({
  icon: statusGlyph({ kind: 'identity', label, tone: 'plain' }).icon ?? undefined,
  means,
})

/** The signs, those a turn needs most first. */
export const SIGNS: readonly Sign[] = [
  status('Tapped', 'Tapped'),
  status('Sick', 'Summoning sick: cannot attack yet'),
  status('Attacking', 'Attacking'),
  status('Blocking', 'Blocking'),
  status('Blocked', 'Attacking and blocked'),
  { icon: HeartCrack, text: '2', means: 'Damage this turn; red when it is enough to destroy it' },
  { text: '+1 ×2', tone: 'bg-support-verified', means: 'Two +1/+1 counters' },
  { icon: LinkIcon, text: '1', means: 'Cards attached to it, such as an Aura' },
  { text: '×2', means: 'Two of the same card in one pile' },
  { icon: Hand, tone: 'bg-support-manual', means: 'By hand: the players carry out a part of its rules' },
  { icon: BookOpenCheck, tone: 'bg-support-read', means: 'The game runs it; a player checked its rules' },
  {
    icon: BookDashed,
    tone: 'bg-support-unverified',
    means: 'The game runs it; nobody has checked its rules yet',
  },
  { icon: Crown, text: '+2', means: 'Commander: costs 2 more to cast' },
  status('Copy', 'A copy of another card'),
  status('Back face', 'Its other face is up'),
  status('Face down', 'Face down'),
  { icon: Layers, text: '2', means: 'Merged from two cards' },
  status('Prepared', 'Prepared'),
  status('Phased out', 'Phased out: treated as if it were not there'),
]
