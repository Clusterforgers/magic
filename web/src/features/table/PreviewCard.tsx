import type { CSSProperties } from 'react'
import { CardImage } from '@/features/cards/CardImage'
import {
  cardImageFallbackUrl,
  cardImageUrl,
  faceOf,
  imageSizeFor,
  imageSourceOf,
} from '@/features/cards/images'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import { CardFace } from './CardFace'
import { CardWidthContext, SIZE_PX } from './ImageFace'
import type { CombatRole } from './cardModel'
import { SIZE } from './cardSize'
import type { CardSize } from './cardSize'

interface PreviewCardProps {
  object: ObjectView
  role: CombatRole | null
  size: CardSize
  /** The picture's width in px, its box being the one of `size` when left out; the picture asked for is `normal` at any width. */
  width?: number
  /** The card is face up to every seat: its face carries the "Revealed" mark. */
  revealed?: boolean
  /** The face whose picture is drawn; the face in use when left out. */
  shown?: number
  /** The name of the face drawn, for its picture's words. */
  shownName?: string | undefined
}

/**
 * The preview's card: the picture of the face shown with the object's state over it and nothing under it, so the
 * picture is all its box holds. The picture asked for is the `normal` one at any width (sharp up to 1.3 times the
 * screen's density): the server's warm-up and the table already hold it, whereas a `large` one is fetched from the CDN
 * behind every other picture of a filling table and leaves the text face, an empty frame, up until it comes.
 */
export function PreviewCard({
  object,
  role,
  size,
  width,
  revealed = false,
  shown,
  shownName,
}: PreviewCardProps) {
  const own = faceOf(object)
  const source = imageSourceOf(object)
  const picture = imageSizeFor(SIZE_PX[size])
  // A width of its own sets the box the face fits (`--card-w`, `--card-h`) the way a row of the table does.
  const fit = width !== undefined
  const box =
    width === undefined
      ? undefined
      : ({ '--card-w': `${width}px`, '--card-h': `${(width * 7) / 5}px` } as CSSProperties)
  return (
    <div data-slot="preview-card" className="grid grid-cols-[minmax(0,1fr)]" style={box}>
      <CardWidthContext.Provider value={width ?? null}>
        {shown !== undefined && shown !== own && source !== null ? (
          <CardImage
            src={cardImageUrl(source, shown, picture)}
            fallback={cardImageFallbackUrl(source, shown, picture)}
            alt={shownName ?? object.name}
            eager
            className={cn('block aspect-[5/7] w-(--card-w)', fit ? null : SIZE[size].vars)}
          >
            <CardFace object={object} role={role} size={size} fit={fit} upright />
          </CardImage>
        ) : (
          <CardFace
            object={object}
            role={role}
            size={size}
            fit={fit}
            upright
            imageSize={picture}
            revealed={revealed}
            handNote={object.note}
          />
        )}
      </CardWidthContext.Provider>
    </div>
  )
}
