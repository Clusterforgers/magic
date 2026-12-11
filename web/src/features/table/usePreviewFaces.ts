/** The printed faces of the card a preview shows, read with the table's cards API. */
import { useContext } from 'react'
import { useCardDetail } from '@/features/builder/useCardDetail'
import { useImageChoice } from '@/features/cards/imageSetting'
import { faceOf, imageSourceOf } from '@/features/cards/images'
import type { CardsApi } from '@/net/cards'
import type { CardFaceView, ObjectView } from '@/protocol/generated'
import { CardsApiContext } from './cardsContext'
import { useDoors } from './useDoors'

/** The printed faces of a card and whether the preview may turn it over. */
export interface PreviewFaces {
  /** The faces as printed; none while they are asked for or cannot be read. */
  faces: readonly CardFaceView[]
  /** The face the object is in use as. */
  own: number
  /** True for a card of several faces with pictures to turn: not a Room, whose halves are doors. */
  flips: boolean
}

const NO_FACES: readonly CardFaceView[] = []

/** The printed faces of `object` from the cards API (the table's by default), for the preview's text and its face switch. */
export function usePreviewFaces(object: ObjectView, given?: CardsApi): PreviewFaces {
  const inherited = useContext(CardsApiContext)
  const { state } = useCardDetail(given ?? inherited, object.identity?.oracle_id ?? null)
  const choice = useImageChoice()
  const doors = useDoors(object)
  const faces = state.status === 'ready' ? state.detail.faces : NO_FACES
  const flips = doors === undefined && faces.length > 1 && imageSourceOf(object) !== null && choice === 'on'
  return { faces, own: faceOf(object), flips }
}
