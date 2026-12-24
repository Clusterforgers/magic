/** The cards a merged permanent is made of, in the preview: small pictures from the top down with what each gives, and the text of the ones under the top card. */
import { useContext } from 'react'
import { useCardDetail } from '@/features/builder/useCardDetail'
import { CardImage } from '@/features/cards/CardImage'
import { cardImageFallbackUrl, cardImageUrl } from '@/features/cards/images'
import { useImageChoice } from '@/features/cards/imageSetting'
import { cn } from '@/lib/utils'
import type { MergedCardView, ObjectView } from '@/protocol/generated'
import { CardsApiContext } from './cardsContext'
import { PreviewSection } from './PreviewParts'
import { RulesText } from './RulesText'

/** The height the row of merged cards takes under the preview's picture (its gap included), in px. */
export const MERGED_ROW_PX = 124

/** One card of a merged permanent and what it gives the permanent. */
export interface MergedPart {
  card: MergedCardView
  /** "On top", "Under it", or "Melded" for the two halves of a melded card. */
  place: string
  /** What the permanent has from this card, in a few words. */
  gives: string
}

/**
 * The cards of a merged permanent from the top down; none for any other object (pure). The top card of a mutated
 * creature gives all but the other cards' abilities (CR 702.140, 729); the two of a melded card give their place to it.
 */
export function mergedParts(object: ObjectView): MergedPart[] {
  const cards = object.merged ?? []
  if (cards.length < 2) return []
  const melded = object.copy === undefined && cards.every((card) => card.name !== object.name)
  return cards.map((card, at) => ({
    card,
    place: melded ? 'Melded' : at === 0 ? 'On top' : 'Under it',
    gives: melded ? `half of ${object.name}` : at === 0 ? 'name, type and size' : 'its abilities',
  }))
}

/** The small picture of a merged card; its name stands beside it, so the picture itself says nothing. */
function MergedPicture({ card }: { card: MergedCardView }) {
  const choice = useImageChoice()
  const source = card.identity === undefined ? null : ({ kind: 'card', identity: card.identity } as const)
  if (choice !== 'on' || source === null) return null
  return (
    <CardImage
      src={cardImageUrl(source, 0, 'small')}
      fallback={cardImageFallbackUrl(source, 0, 'small')}
      alt=""
      eager
      className="block aspect-[5/7] w-14 shrink-0"
    >
      <span className="block size-full rounded-sm border border-border bg-popover" />
    </CardImage>
  )
}

/**
 * The merged cards as a row under the picture or a list beside it. In a pinned preview each is a button that shows the
 * card large in the picture's place (`onShow`), the one shown pressed; a hovered preview takes no pointer, so there they
 * are plain.
 */
export function MergedCards({
  parts,
  shown,
  onShow,
}: {
  parts: readonly MergedPart[]
  shown: number
  onShow?: ((at: number) => void) | undefined
}) {
  if (parts.length === 0) return null
  return (
    <div data-slot="preview-merged" className="grid gap-1">
      <p className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">
        {parts.length} cards in one
      </p>
      <ul aria-label="Cards merged into this one, from the top" className="flex flex-wrap gap-1.5">
        {parts.map(({ card, place, gives }, at) => {
          const face = (
            <>
              <MergedPicture card={card} />
              <span className="grid min-w-0 content-center gap-0.5 leading-tight">
                <span className="text-xs text-muted-foreground">{place}</span>
                <span className="text-sm font-semibold">{card.name}</span>
                <span className="text-xs text-muted-foreground">{gives}</span>
              </span>
            </>
          )
          const box = 'flex w-full min-w-0 gap-2 rounded-md bg-muted p-1.5 text-left'
          return (
            <li key={card.id} data-merged-card={card.id} className="flex min-w-36 flex-1">
              {onShow === undefined ? (
                <div className={box}>{face}</div>
              ) : (
                <button
                  type="button"
                  aria-pressed={at === shown}
                  title={`Show ${card.name} large`}
                  onClick={() => onShow(at)}
                  className={cn(
                    box,
                    'outline-none hover:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-ring',
                    at === shown && 'ring-2 ring-primary',
                  )}
                >
                  {face}
                </button>
              )}
            </li>
          )
        })}
      </ul>
    </div>
  )
}

/** The printed text of one card under the top one, which the permanent's own text leaves out. */
function UnderText({ card }: { card: MergedCardView }) {
  const { state } = useCardDetail(useContext(CardsApiContext), card.identity?.oracle_id ?? null)
  const text = state.status === 'ready' ? (state.detail.faces[0]?.oracle_text ?? '') : ''
  if (text === '') return null
  return (
    <PreviewSection title={`Also from ${card.name}`} slot="preview-merged-text">
      <p className="leading-snug whitespace-pre-line select-text">
        <RulesText text={text} />
      </p>
    </PreviewSection>
  )
}

/** The text of every card under the top one of a mutated creature; a melded card has the text of neither half. */
export function MergedTexts({ parts }: { parts: readonly MergedPart[] }) {
  return parts
    .filter((part) => part.place === 'Under it')
    .map((part) => <UnderText key={part.card.id} card={part.card} />)
}
