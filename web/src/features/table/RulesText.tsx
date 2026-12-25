/**
 * Rules text as the preview draws it: mana symbols as the card's coloured discs, the tap and untap marks as icons, each
 * "target …" phrase with a crosshair and set apart, and keywords as `KeywordText` does. Every symbol keeps its printed
 * form for a screen reader and for copying, so the text reads the same without the pictures.
 */
import { Crosshair } from 'lucide-react'
import { KeywordText } from './KeywordLater'
import { rulesPieces, splitCost } from './rulesText'
import { ManaMark, TapMark } from './SymbolText'

const SYMBOL = 'mx-px inline-flex size-4 align-[-3px] text-xs'

/** One rules text in pieces. */
export function RulesText({ text, className }: { text: string; className?: string }) {
  return (
    <span className={className}>
      {rulesPieces(text).map((piece, index) => {
        switch (piece.kind) {
          case 'text':
            return <KeywordText key={index} text={piece.text} />
          case 'mana':
            return <ManaMark key={index} pip={piece.pip} text={piece.text} sizeClass={SYMBOL} />
          case 'tap':
          case 'untap':
            return <TapMark key={index} kind={piece.kind} text={piece.text} sizeClass={SYMBOL} />
          case 'target':
            return (
              <span key={index} data-slot="rules-target" className="font-medium text-foreground">
                <Crosshair aria-hidden="true" className="mr-0.5 inline size-3 align-[-1px] text-primary" />
                <KeywordText text={piece.text} />
              </span>
            )
        }
      })}
    </span>
  )
}

/**
 * An activated ability: its keyword name in bold, the cost in a tinted box, then the effect. The words are those of the
 * card (`text`), so an ability without a cost is its effect alone.
 */
export function AbilityLine({ text, keyword }: { text: string; keyword?: string | undefined }) {
  const inner = keyword !== undefined && text.startsWith(`${keyword} (`) && text.endsWith(')')
  const body = inner && keyword !== undefined ? text.slice(keyword.length + 2, -1) : text
  const { cost, effect } = splitCost(body)
  return (
    <span data-text={text}>
      {inner && keyword !== undefined ? (
        <b className="font-semibold">
          <RulesText text={keyword} />{' '}
        </b>
      ) : null}
      {cost === '' ? null : (
        <>
          <span data-slot="ability-cost" className="rounded bg-muted px-1 py-px font-medium">
            <RulesText text={cost} />
          </span>
          {': '}
        </>
      )}
      <RulesText text={effect} />
    </span>
  )
}
