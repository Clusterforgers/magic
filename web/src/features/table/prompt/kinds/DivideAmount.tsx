import { useId, useMemo, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { useSeatNamer } from '../../names'
import { askerWords } from '../choiceText'
import { uniqueNames } from '../combatText'
import { divideSentence, divisionAnswer, evenShares, judgeShares, mostFor, setShare } from '../divideText'
import { markCards, useCardMarks } from '../marks'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { ShareRow } from '../ShareRow'
import { objectWords, targetKey } from '../targetText'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus } from '../usePromptKeys'

/**
 * DivideAmount, asked where the targets were chosen without their shares (`shares.ts` asks both at once): the total of a spell or ability (damage, counters) is divided among its targets, each getting at
 * least one. One row per target, in the order the engine lists them: the card's picture or the player's name and a
 * stepper (the minus and plus buttons, the arrow keys or a typed number); a share never goes past what the other
 * targets leave. The split starts even, as the response clock would answer, so the common case is one press of
 * Confirm; the line beside Confirm, above the rows, counts what is left to give and Confirm waits until nothing is. A cast can be
 * taken back with Undo or Escape; a triggered ability that divides as it goes on the stack cannot. Targets that are cards on
 * the table are marked, and a click on one moves focus to its row.
 */
export const DivideAmountPrompt: PromptComponent<'DivideAmount'> = ({ options }) => {
  const { total, among, text = '' } = options
  const { answer, selection } = usePrompt()
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  const statusId = useId()
  const formId = useId()
  const inputs = useRef(new Map<ObjectId, HTMLInputElement>())
  const first = useRef<HTMLInputElement | null>(null)
  useDefaultFocus(first)

  const objectIds = useMemo(
    () => among.flatMap((target) => ('Object' in target ? [target.Object.id] : [])),
    [among],
  )
  const known = useObjects(useMemo(() => [options.source, ...objectIds], [options.source, objectIds]))
  const source = known[0]
  const labels = useMemo(() => {
    const byId = new Map(
      known.flatMap((object) => (object === undefined ? [] : [[object.id, object] as const])),
    )
    const names = uniqueNames(objectIds.map((id) => ({ id, name: byId.get(id)?.name ?? 'an object' })))
    return among.map((target) => {
      if ('Player' in target) {
        const name = seatName(target.Player)
        return target.Player === me ? `${name} (you)` : name
      }
      const { id } = target.Object
      const object = byId.get(id)
      const name = names.get(id) ?? 'an object'
      return object === undefined ? name : objectWords(object, name, seatName)
    })
  }, [known, among, objectIds, seatName, me])

  // Until the player changes a number, the split is the even one.
  const [edited, setEdited] = useState<readonly number[] | null>(null)
  const shares = edited !== null && edited.length === among.length ? edited : evenShares(total, among.length)
  const verdict = judgeShares(total, shares)

  const marks = useMemo(
    () =>
      markCards(
        [],
        objectIds,
        objectIds.filter((id) => selection.has(id)),
      ),
    [objectIds, selection],
  )
  const focusRow = (id: ObjectId): void => {
    selection.set([id])
    inputs.current.get(id)?.focus()
  }
  useCardMarks(marks, focusRow, { toggles: true })

  const confirm = (event?: FormEvent): void => {
    event?.preventDefault()
    if (verdict.legal) answer(divisionAnswer(among, shares))
  }

  return (
    <PromptLayout
      text={divideSentence(askerWords(source?.name), text, total)}
      choices={
        <form id={formId} data-slot="divide-split" className="w-full" onSubmit={confirm}>
          <button type="submit" hidden tabIndex={-1} />
          <ul
            aria-label="Amount for each target"
            className="grid max-h-64 grid-cols-[repeat(auto-fill,minmax(min(100%,22rem),1fr))] gap-x-4 gap-y-1.5 overflow-y-auto"
          >
            {among.map((target, index) => {
              const share = shares[index] ?? 1
              const objectId = 'Object' in target ? target.Object.id : undefined
              return (
                <ShareRow
                  key={targetKey(target)}
                  target={target}
                  label={labels[index] ?? 'a target'}
                  share={share}
                  max={mostFor(shares, index, total)}
                  active={objectId !== undefined && selection.has(objectId)}
                  inputRef={(element) => {
                    if (index === 0) first.current = element
                    if (objectId === undefined) return
                    if (element === null) inputs.current.delete(objectId)
                    else inputs.current.set(objectId, element)
                  }}
                  onEnter={() => (objectId === undefined ? selection.clear() : selection.set([objectId]))}
                  onLeave={() => selection.clear()}
                  onChange={(wanted) => setEdited(setShare(shares, index, wanted, total))}
                />
              )
            })}
          </ul>
        </form>
      }
    >
      <Button
        type="submit"
        form={formId}
        className="h-10 px-4"
        disabled={!verdict.legal}
        aria-describedby={statusId}
      >
        Confirm
      </Button>
      {options.can_cancel === true ? (
        <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
      ) : null}
      <p
        id={statusId}
        role="status"
        data-slot="divide-status"
        data-legal={verdict.legal}
        data-left={verdict.left}
        className="min-w-0 text-sm"
      >
        {verdict.status}
      </p>
    </PromptLayout>
  )
}
