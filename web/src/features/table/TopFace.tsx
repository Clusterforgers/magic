import { memo } from 'react'
import type { CSSProperties } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { CardFace } from './CardFace'
import { CardWidthContext } from './ImageFace'

/** The box of a small picture `width` px wide on a chip, with the measures the face in it draws itself to. */
export function thumbBox(width: number): CSSProperties {
  const height = Math.round(width * 1.4)
  return { width, height, '--card-w': `${width}px`, '--card-h': `${height}px` } as CSSProperties
}

/** The face of a zone's top card. It reads its own object and is memoised, so a batch redraws it only when that card changes. */
export const TopFace = memo(function TopFace({ id, width }: { id: number; width: number }) {
  const object = usePlay((state) => state.objectsById[id])
  if (object === undefined) return null
  return (
    <CardWidthContext.Provider value={width}>
      <CardFace object={object} role={null} size="compact" fit imageSize="small" upright />
    </CardWidthContext.Provider>
  )
})
