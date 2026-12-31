/** What each sign on a card says in plain words, and the keys of the table, for the help menu (`CardSigns`). */
import { BookDashed, BookOpenCheck, Crown, Hand, HeartCrack, Layers, Link as LinkIcon } from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { newsIcon, statusGlyph } from './narrowMarks'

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

const NEWS_TONE = 'bg-background text-foreground'
const news = (label: string, means: string): Sign => ({
  icon: newsIcon(label),
  tone: NEWS_TONE,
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
  {
    text: 'New',
    tone: NEWS_TONE,
    means: 'New since your last turn, until your first play; "Grew" and "Taken" (changed hands) as well',
  },
  news('New', '"New" on a small card'),
  news('Grew', '"Grew" on a small card'),
  news('Taken', '"Taken" on a small card: it changed hands'),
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

/** A key or a press and what it does. */
export interface KeyHelp {
  press: string
  means: string
}

/** The presses that hold for every card, then the keys of the table. */
export const KEYS: readonly KeyHelp[] = [
  { press: 'Hold a card', means: 'Read all of it; that never plays or chooses it' },
  { press: 'Right-click', means: 'Read it, with its commands beside it' },
  { press: 'R', means: 'Read the card under the mouse or the focus' },
  { press: 'M', means: 'Commands of the card you read' },
  { press: 'Esc', means: 'Close the card, or go back' },
  { press: 'Space', means: 'Press the main button' },
  { press: 'Enter', means: 'End your turn' },
  { press: 'Arrows', means: 'Go from card to card' },
]
