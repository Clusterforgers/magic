import { useRef } from 'react'
import type { MouseEvent, ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { cardElement, markedCards } from './cardBox'
import { isRepeatPress, useCarryOver } from './carryOver'
import { useBoxAt } from './useBoxAt'
import type { ObjectId } from '@/protocol/generated'

/**
 * The box at a card on the table (`useBoxAt`): it lies over the boards and moves nothing, off the cards a press on which answers it too. The second press of a double click that opened its question answers nothing.
 */
export function CardBox({
  card,
  session,
  children,
}: {
  card: ObjectId
  session: object
  children: ReactNode
}) {
  const box = useRef<HTMLDivElement>(null)
  const early = useCarryOver(session)
  useBoxAt(box, () => cardElement(card), card, markedCards)
  const guard = (event: MouseEvent): void => {
    if (!early || !isRepeatPress(event)) return
    event.preventDefault()
    event.stopPropagation()
  }
  return createPortal(
    <div ref={box} data-slot="card-box" data-card={card} className="card-box" onClickCapture={guard}>
      {children}
    </div>,
    document.body,
  )
}
