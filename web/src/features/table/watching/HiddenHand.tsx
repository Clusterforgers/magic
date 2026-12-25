import { HandBacks } from '../Hand'

/** A hand a spectator may not see, in the hand dock: card backs, and why. */
export function HiddenHand({ count, words }: { count: number; words: string }) {
  return (
    <div
      data-slot="hidden-hand"
      className="flex max-w-full flex-col items-center gap-2 self-center text-center max-sm:gap-1"
    >
      <HandBacks count={count} />
      <p className="text-sm text-pretty text-muted-foreground">{words}</p>
    </div>
  )
}
