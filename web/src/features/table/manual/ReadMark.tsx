/** How a card says its rules run on a draft: the mark on the face, "Read" once a player read it, else "Unverified". */
import { BookDashed, BookOpenCheck } from 'lucide-react'
import { ON_A_READ } from '@/lib/byHand'
import { UNVERIFIED, UNVERIFIED_MEANING } from '@/lib/toRead'
import { cn } from '@/lib/utils'
import type { ObjectView } from '@/protocol/generated'
import type { ByHandSpot } from './ByHand'

/** What the mark says in a word: "Read" once a player read the draft, else "Unverified"; null for a card without the mark. */
export function readWord(object: ObjectView): string | null {
  if (object.read !== true) return null
  return object.unverified === true ? UNVERIFIED : 'Read'
}

/**
 * The mark of a card whose rules run on a draft (`ObjectView.read`): an icon and "Read" in the `support-read` colour, or
 * "Unverified" with a dashed book in the `support-unverified` colour while no player has read it
 * (`ObjectView.unverified`); the icon alone where the word has no room. It only shows; the card's preview says more. On
 * a text face (`spot="chip"`) it is as low as the other marks, over a picture it is the size of the by-hand mark.
 */
export function ReadMark({
  object,
  spot,
  compact,
  text,
}: {
  object: ObjectView
  spot: ByHandSpot
  compact: boolean
  text: string
}) {
  const word = readWord(object)
  if (word === null) return null
  const unverified = object.unverified === true
  const Icon = unverified ? BookDashed : BookOpenCheck
  return (
    <span
      data-slot="card-read"
      data-spot={spot}
      data-unverified={unverified || undefined}
      title={unverified ? UNVERIFIED_MEANING : ON_A_READ}
      aria-hidden="true"
      className={cn(
        'inline-flex items-center justify-center rounded-full font-semibold whitespace-nowrap text-background shadow-sm',
        unverified ? 'bg-support-unverified' : 'bg-support-read',
        spot === 'chip' ? 'h-4 min-w-5 gap-0.5' : 'h-6 min-w-6 gap-1 border border-background px-1',
        spot === 'chip' && (compact ? 'px-1' : 'px-1.5'),
        text,
      )}
    >
      <Icon aria-hidden="true" className="size-3 shrink-0" />
      {compact ? null : <span>{word}</span>}
    </span>
  )
}
