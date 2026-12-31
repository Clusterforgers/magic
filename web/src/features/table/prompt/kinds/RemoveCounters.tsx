import { useId, useMemo, useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { Button } from '@/components/ui/button'
import type { ObjectId, Target } from '@/protocol/generated'
import { counterName } from '../../cardModel'
import { askerWords } from '../choiceText'
import { uniqueNames } from '../combatText'
import { markCards, useCardMarks, useCardNotes } from '../marks'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import {
  judgeTaken,
  mostOf,
  movedFrom,
  pressCard,
  removedAnswer,
  removeLabel,
  rowNote,
  setTaken,
  takenOff,
} from '../removeText'
import { ShareRow } from '../ShareRow'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useObjects } from '../useCombatNames'
import { useDefaultFocus } from '../usePromptKeys'

/**
 * RemoveCounters: which counters go when a cost removes some from among several permanents (CR 601.2b, 118.3). One row
 * for each kind of counter on each permanent, however many there are: its name, what it holds or keeps, and a stepper
 * from none to all. Every row starts at none. At the total one more takes one back from the row that gives most, which
 * the line beside Confirm says, so changing one's mind is one press. A press on a permanent on the table is its plus
 * button, and what it gives stands on it ("−2"). Confirm waits for the total; a cast can be taken back with Undo or
 * Escape.
 */
export const RemoveCountersPrompt: PromptComponent<'RemoveCounters'> = ({ options }) => {
  const { source: sourceId, total, from, text } = options
  const { answer, selection } = usePrompt()
  const statusId = useId()
  const formId = useId()
  const first = useRef<HTMLInputElement | null>(null)
  useDefaultFocus(first)

  const ids = useMemo(() => [...new Set(from.map((row) => row.on))], [from])
  const known = useObjects(useMemo(() => [sourceId, ...ids], [sourceId, ids]))
  const source = known[0]
  const names = useMemo(() => {
    const byId = new Map(known.flatMap((object) => (object === undefined ? [] : [[object.id, object.name]])))
    return uniqueNames(ids.map((id) => ({ id, name: byId.get(id) ?? 'a permanent' })))
  }, [known, ids])

  const [chosen, setChosen] = useState<readonly number[]>([])
  const [moved, setMoved] = useState<ObjectId | null>(null)
  const taken = useMemo(() => from.map((_, at) => chosen[at] ?? 0), [from, chosen])
  const verdict = judgeTaken(total, taken)
  const change = (next: readonly number[]): void => {
    const gave = movedFrom(taken, next)
    setMoved(gave === null ? null : (from[gave]?.on ?? null))
    setChosen(next)
  }
  const said = moved === null ? verdict.status : `1 moved from ${names.get(moved) ?? 'another'}.`

  const marks = useMemo(
    () =>
      markCards(
        [],
        ids,
        ids.filter((id) => from.some((row, at) => row.on === id && (taken[at] ?? 0) > 0)),
      ),
    [ids, from, taken],
  )
  const notes = useMemo(
    () =>
      new Map(
        [...takenOff(from, taken)].map(
          ([id, count]) =>
            [
              id,
              { label: `−${count}`, words: `gives ${count === 1 ? '1 counter' : `${count} counters`}` },
            ] as const,
        ),
      ),
    [from, taken],
  )
  useCardNotes(notes)
  const press = (id: ObjectId): void => change(pressCard(from, taken, id, total))
  useCardMarks(marks, press, { toggles: true })

  const confirm = (event?: FormEvent): void => {
    event?.preventDefault()
    if (verdict.legal) answer(removedAnswer(taken))
  }

  return (
    <PromptLayout
      text={`${askerWords(source?.name)}: ${text}`}
      choices={
        <form id={formId} data-slot="remove-counters" className="w-full" onSubmit={confirm}>
          <button type="submit" hidden tabIndex={-1} />
          <ul
            aria-label="Counters to remove"
            className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,22rem),1fr))] gap-x-4 gap-y-2"
          >
            {from.map((row, at) => {
              const kind = counterName(row.counter)
              const target: Target = { Object: { id: row.on, counter: 0 } }
              const several = from.some((other, index) => index !== at && other.on === row.on)
              const name = names.get(row.on) ?? 'a permanent'
              const most = mostOf(from, at, total)
              const set = (wanted: number): void => change(setTaken(from, taken, at, wanted, total))
              return (
                <ShareRow
                  key={`${row.on}:${kind}`}
                  target={target}
                  face={false}
                  label={name}
                  spoken={several ? `${name}, ${kind}` : undefined}
                  note={rowNote(row, taken[at] ?? 0)}
                  share={taken[at] ?? 0}
                  min={0}
                  max={most}
                  onAll={() => set(most)}
                  mostLabel="Max"
                  active={selection.has(row.on)}
                  inputRef={(element) => {
                    if (at === 0) first.current = element
                  }}
                  onEnter={() => selection.set([row.on])}
                  onLeave={() => selection.clear()}
                  onChange={set}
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
        data-slot="remove-confirm"
        disabled={!verdict.legal}
        aria-describedby={statusId}
      >
        {removeLabel(total)}
      </Button>
      {options.can_cancel === true ? (
        <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
      ) : null}
      <p
        id={statusId}
        role="status"
        data-slot="remove-status"
        data-legal={verdict.legal}
        className="min-w-0 text-sm"
      >
        {said}
      </p>
    </PromptLayout>
  )
}
