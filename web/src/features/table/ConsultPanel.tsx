/** The panel of a team consult (CR 805.3a): a teammate's hand and the suggestions; loaded once the panel opens. */
import { useState } from 'react'
import type { CSSProperties } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { PopoverTitle } from '@/components/ui/popover'
import { useGame, usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId, PlayerId } from '@/protocol/generated'
import { CardFace } from './CardFace'
import { adviceText } from './consult'
import { useSeatNamer } from './names'

const NONE: readonly ObjectId[] = []

/** The cards of `seat`'s hand the viewer sees, in order. */
function useHand(seat: PlayerId): readonly ObjectId[] {
  return usePlay(
    useShallow((state) => state.view?.players.find((player) => player.seat === seat)?.hand.cards ?? NONE),
  )
}

function ConsultCard({ id, chosen, pick }: { id: ObjectId; chosen: boolean; pick: (() => void) | null }) {
  const object = usePlay((state) => state.objectsById[id])
  if (object === undefined) return null
  const face = <CardFace object={object} role={null} size="normal" fit />
  return (
    <li className="grid h-(--card-h) w-(--card-w) place-items-center">
      {pick === null ? (
        face
      ) : (
        <button
          type="button"
          aria-pressed={chosen}
          aria-label={object.name}
          onClick={pick}
          className={cn(
            'grid size-full place-items-center rounded-md outline-offset-2 transition-transform motion-reduce:transition-none',
            chosen ? 'translate-y-[-6px] outline-2 outline-brass' : 'opacity-90 hover:opacity-100',
          )}
        >
          {face}
        </button>
      )}
    </li>
  )
}

/**
 * Advice on one teammate's opening decision (CR 805.3a): their hand, and Suggest keep and Suggest mulligan while they
 * decide, or the cards they owe picked from their hand and sent as a suggestion while they bottom. The teammate sees it
 * beside their own answers and still decides.
 */
export function ConsultPanel({ seat }: { seat: PlayerId }) {
  const { session } = useGame()
  const name = useSeatNamer()
  const hand = useHand(seat)
  const status = usePlay((state) => state.view?.players.find((player) => player.seat === seat)?.mulligan)
  const sent = usePlay((state) => state.advice[seat])
  const me = usePlay((state) => state.seat)
  const names = usePlay((state) => state.objectsById)
  const [picked, setPicked] = useState<readonly ObjectId[]>(NONE)
  const owed = typeof status === 'object' && 'Bottoming' in status ? status.Bottoming : null
  const chosen = picked.filter((id) => hand.includes(id))
  const pick = (id: ObjectId): void => {
    if (chosen.includes(id)) setPicked(chosen.filter((each) => each !== id))
    else if (owed !== null && chosen.length < owed) setPicked([...chosen, id])
  }
  const who = name(seat)
  const card = (id: ObjectId): string => names[id]?.name ?? 'a card'
  return (
    <div data-slot="consult-panel" data-seat={seat} className="grid gap-2">
      <PopoverTitle className="text-sm font-semibold">
        {owed === null ? `${who} is deciding on their hand` : `${who} puts ${owed} on the bottom`}
      </PopoverTitle>
      {hand.length === 0 ? (
        <p className="text-sm text-muted-foreground">Their hand is hidden at this table.</p>
      ) : (
        <ul
          role="list"
          aria-label={`${who}'s hand`}
          style={{ '--card-w': '4.5rem', '--card-h': '6.3rem' } as CSSProperties}
          className="flex flex-wrap justify-center gap-1.5 pt-1.5"
        >
          {hand.map((id) => (
            <ConsultCard
              key={id}
              id={id}
              chosen={chosen.includes(id)}
              pick={owed === null ? null : () => pick(id)}
            />
          ))}
        </ul>
      )}
      <div className="flex flex-wrap items-center justify-end gap-2">
        {owed === null ? (
          <>
            <Button size="sm" variant="outline" onClick={() => session.consult(seat, 'Keep')}>
              Suggest keep
            </Button>
            <Button size="sm" variant="outline" onClick={() => session.consult(seat, 'Mulligan')}>
              Suggest mulligan
            </Button>
          </>
        ) : (
          <Button
            size="sm"
            variant="outline"
            disabled={chosen.length !== owed}
            onClick={() => session.consult(seat, { Bottom: [...chosen] })}
          >
            Suggest {chosen.length} of {owed}
          </Button>
        )}
      </div>
      {sent === undefined ? null : (
        <p role="status" className="text-sm text-muted-foreground">
          {adviceText(sent.advice, sent.from === me ? 'You' : name(sent.from), sent.from === me, card)}
        </p>
      )}
    </div>
  )
}
