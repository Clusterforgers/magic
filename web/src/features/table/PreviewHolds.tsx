/** The other cards a card holds or stands for, in the preview: small pictures with what ties each to the card, and the text of the ones merged under it. */
import { useContext } from 'react'
import { useCardDetail } from '@/features/builder/useCardDetail'
import { CardImage } from '@/features/cards/CardImage'
import { cardImageFallbackUrl, cardImageUrl } from '@/features/cards/images'
import { useImageChoice } from '@/features/cards/imageSetting'
import { cn } from '@/lib/utils'
import { CardsApiContext } from './cardsContext'
import { holdsTitle, MOST_LINES, MOST_PICTURES } from './holds'
import type { Hold } from './holds'
import { PreviewSection } from './PreviewParts'
import { RulesText } from './RulesText'

/** The small picture of a tile; its name stands beside it, so the picture itself says nothing. */
function HoldPicture({ hold }: { hold: Hold }) {
  const pictures = useImageChoice() === 'on'
  const { identity } = hold
  const blank = (
    <span className="grid size-full place-items-center rounded-sm border border-border bg-popover text-sm font-semibold text-muted-foreground">
      {hold.name.charAt(0)}
    </span>
  )
  if (identity === undefined || !pictures)
    return (
      <span aria-hidden="true" className="block aspect-[5/7] w-12 shrink-0">
        {blank}
      </span>
    )
  const source = { kind: 'card', identity } as const
  return (
    <CardImage
      src={cardImageUrl(source, 0, 'small')}
      fallback={cardImageFallbackUrl(source, 0, 'small')}
      alt=""
      eager
      className="block aspect-[5/7] w-12 shrink-0"
    >
      {blank}
    </CardImage>
  )
}

function HoldWords({ hold }: { hold: Hold }) {
  return (
    <span className="grid min-w-0 content-center gap-0.5 leading-tight">
      <span className="text-xs text-muted-foreground">{hold.place}</span>
      <span className="text-sm font-semibold">{hold.name}</span>
      {hold.gives === '' ? null : <span className="text-xs text-muted-foreground">{hold.gives}</span>}
    </span>
  )
}

/** Many tiles under a hovered card: a line for each. */
function HoldLines({ holds }: { holds: readonly Hold[] }) {
  const shown = holds.length > MOST_LINES + 1 ? holds.slice(0, MOST_LINES) : holds
  const rest = holds.length - shown.length
  return (
    <>
      {shown.map((hold) => (
        <li key={hold.key} data-hold={hold.kind} className="w-full leading-snug">
          <span className="text-muted-foreground">{hold.place}: </span>
          <span className="font-semibold">{hold.name}</span>
          {hold.gives === '' ? null : `, ${hold.gives}`}
        </li>
      ))}
      {rest === 0 ? null : <li className="text-muted-foreground">and {rest} more</li>}
    </>
  )
}

/**
 * The tiles as a row under the picture or a list beside it. In a pinned preview one with a printed card is a button that
 * shows it large in the picture's place (`onShow`), the one shown pressed; a hovered preview takes no pointer, so there
 * they are plain, and more than fit a row are lines.
 */
export function HoldTiles({
  holds,
  shown,
  onShow,
}: {
  holds: readonly Hold[]
  shown: string | null
  onShow?: ((key: string | null) => void) | undefined
}) {
  if (holds.length === 0) return null
  const title = holdsTitle(holds)
  const lines = onShow === undefined && holds.length > MOST_PICTURES
  return (
    <div data-slot="preview-holds" className="grid gap-1">
      {title === null ? null : (
        <p className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">{title}</p>
      )}
      <ul
        aria-label={title === null ? 'Cards with this one' : 'Cards merged into this one, from the top'}
        className={cn('flex flex-wrap gap-1.5', lines && 'gap-1 rounded-md bg-muted px-2.5 py-2 text-sm')}
      >
        {lines ? (
          <HoldLines holds={holds} />
        ) : (
          holds.map((hold) => {
            const face = (
              <>
                <HoldPicture hold={hold} />
                <HoldWords hold={hold} />
              </>
            )
            const box = 'flex w-full min-w-0 gap-2 rounded-md bg-muted p-1.5 text-left'
            // The first card of a merged permanent is the card shown: a press on it goes back.
            const at = hold.place === 'On top' ? null : hold.key
            return (
              <li key={hold.key} data-hold={hold.kind} className="flex min-w-36 flex-1">
                {onShow === undefined || hold.identity === undefined ? (
                  <div className={box}>{face}</div>
                ) : (
                  <button
                    type="button"
                    aria-pressed={at === shown}
                    title={`Show ${hold.name} large`}
                    onClick={() => onShow(at === shown ? null : at)}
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
          })
        )}
      </ul>
    </div>
  )
}

/** The printed text of one card under the top one, which the permanent's own text leaves out. */
function UnderText({ hold }: { hold: Hold }) {
  const { state } = useCardDetail(useContext(CardsApiContext), hold.identity?.oracle_id ?? null)
  const text = state.status === 'ready' ? (state.detail.faces[0]?.oracle_text ?? '') : ''
  if (text === '') return null
  return (
    <PreviewSection title={`Also from ${hold.name}`} slot="preview-merged-text">
      <p className="leading-snug whitespace-pre-line select-text">
        <RulesText text={text} />
      </p>
    </PreviewSection>
  )
}

/** The text of every card under the top one of a mutated creature; a melded card has the text of neither half. */
export function MergedTexts({ holds }: { holds: readonly Hold[] }) {
  return holds
    .filter((hold) => hold.place === 'Under it')
    .map((hold) => <UnderText key={hold.key} hold={hold} />)
}
