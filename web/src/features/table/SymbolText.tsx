/**
 * A sentence of the table with its symbols drawn: every mana symbol in braces (`{5}`, `{U}`, `{W/P}`, `{X}`) as the
 * coloured disc a card's cost has, the tap and untap marks as icons, at the height of the words around them. Each symbol
 * keeps its printed form for a screen reader and for copying, so the line reads the same without the pictures.
 */
import { RotateCcw, RotateCw } from 'lucide-react'
import { Fragment } from 'react'
import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'
import type { ManaPip } from './cardModel'
import { PIP } from './cardSize'
import { Pip } from './ManaPips'
import { symbolPieces } from './rulesText'

/** A symbol as high as the line's words, whatever their size: its letter is 0.8 of theirs, and the em of the disc are the letter's. */
export const SYMBOL_INLINE = 'relative -top-[0.08em] mx-px inline-flex size-[1.5em] align-middle text-[0.8em]'

/** One mana symbol in a line of words: its disc, and the printed symbol (`text`, "{G}") for a screen reader. */
export function ManaMark({
  pip,
  text,
  sizeClass = SYMBOL_INLINE,
}: {
  pip: ManaPip
  text: string
  sizeClass?: string
}) {
  return (
    <span data-symbol={pip.symbol}>
      <span className="sr-only">{text}</span>
      {pip.split === undefined ? (
        // The letter is drawn by CSS, so the line's text stays the printed words.
        <span
          aria-hidden="true"
          data-letter={pip.text}
          className={cn(
            sizeClass,
            'items-center justify-center rounded-full leading-none font-bold ring-1 ring-foreground/25 before:content-[attr(data-letter)]',
            PIP[pip.tone],
          )}
        />
      ) : (
        <Pip pip={pip} sizeClass={sizeClass} />
      )}
    </span>
  )
}

/** The tap or untap mark in a line of words. */
export function TapMark({
  kind,
  text,
  sizeClass = SYMBOL_INLINE,
}: {
  kind: 'tap' | 'untap'
  text: string
  sizeClass?: string
}) {
  const Icon = kind === 'tap' ? RotateCw : RotateCcw
  return (
    <span data-symbol={kind}>
      <span className="sr-only">{text}</span>
      <span
        aria-hidden="true"
        className={cn(
          sizeClass,
          'items-center justify-center rounded-full bg-muted text-foreground ring-1 ring-foreground/25',
        )}
      >
        <Icon className="size-[1em]" strokeWidth={3} />
      </span>
    </span>
  )
}

/** Whether `text` holds a symbol in braces; a line without one is drawn as it is. */
function hasSymbol(text: string): boolean {
  return /\{[^{}]+\}/.test(text)
}

/**
 * `text` with its symbols drawn. `words` draws the words between the symbols (the log marks keywords in them); they are
 * plain text without it.
 */
export function SymbolText({ text, words }: { text: string; words?: (text: string) => ReactNode }) {
  if (!hasSymbol(text)) return words === undefined ? text : words(text)
  return symbolPieces(text).map((piece, index) => {
    switch (piece.kind) {
      case 'mana':
        return <ManaMark key={index} pip={piece.pip} text={piece.text} />
      case 'tap':
      case 'untap':
        return <TapMark key={index} kind={piece.kind} text={piece.text} />
      default:
        // Bare text between the symbols: an accessible name read off the line keeps its spaces.
        return <Fragment key={index}>{words === undefined ? piece.text : words(piece.text)}</Fragment>
    }
  })
}
