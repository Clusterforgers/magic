import { memo, useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { tapMark } from './manaMade'
import type { Gives, MadeBy, TapYield } from './manaMade'
import { madeByWords, ManaMade } from './ManaMade'
import { KindsDisc } from './ManaPips'
import { ManaDot } from './ManaPool'

/**
 * The preview's row for what a tap of a permanent gives (`tapsFor`): "Makes" and the symbols, in words to a screen
 * reader, then who makes how much of it where that is not the permanent alone (`makersOf`).
 */
export function ManaPreviewLine({ gives, by }: { gives: Gives; by: MadeBy | null }) {
  return (
    <div data-slot="preview-mana" className="contents">
      <dt className="text-muted-foreground">Makes</dt>
      <dd>
        <ManaMade gives={gives} sizeClass="size-4 text-xs" words />
        {by === null ? null : (
          <span data-slot="preview-mana-by" className="block">
            {madeByWords(by)}
          </span>
        )}
      </dd>
    </div>
  )
}

/** What a tap gives where it is other than one mana: its symbol, or one disc of the kinds, and the number. */
export function YieldMark({ mark }: { mark: TapYield }) {
  const [only, ...more] = mark.kinds
  return (
    <>
      {only !== undefined && more.length === 0 ? (
        <ManaDot type={only} className="size-3.5" />
      ) : (
        <KindsDisc kinds={mark.kinds} className="size-3.5" />
      )}
      {mark.most}
    </>
  )
}

/**
 * A quiet mark in the bottom left corner of a permanent (the artist line of a picture, clear of the art and the rules
 * text) whose tap gives other than one mana: its symbol and the number, whoever holds the permanent. A land
 * that makes one and a tapped one wear nothing; under another card the mark stands on the name line (`HeadMarks`). Decoration without a pointer; the preview says the same in words.
 */
export const ManaStrip = memo(function ManaStrip({ id, className }: { id: ObjectId; className?: string }) {
  const object = usePlay((state) => state.objectsById[id])
  const mark = useMemo(() => (object === undefined ? null : tapMark(object)), [object])
  if (mark === null) return null
  return (
    <span
      aria-hidden="true"
      data-slot="mana-strip"
      data-most={mark.most}
      className={cn(
        'pointer-events-none absolute bottom-[1.5%] left-[3%] z-10 flex items-center gap-0.5 rounded-full bg-background/85 py-px pr-1 pl-0.5 text-xs leading-none font-semibold text-foreground tabular-nums',
        className,
      )}
    >
      <YieldMark mark={mark} />
    </span>
  )
})
