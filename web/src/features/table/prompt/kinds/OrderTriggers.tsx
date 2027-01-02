import { useShallow } from 'zustand/react/shallow'
import { useEffect, useMemo, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useGame, usePlay } from '@/features/game/gameContext'
import type { ObjectView, TriggerEntry } from '@/protocol/generated'
import { orderRule } from '../../autoSkips'
import { RulesText } from '../../RulesText'
import { useCoarsePointer } from '../../useCoarsePointer'
import { ArtDisc, LeadChip } from '../detail/AskerChip'
import { usePreviewHandlers, useReadKey } from '../../usePreviewHandlers'
import { lightHandlers, publishBadges } from '../detail/boardBadges'
import type { BoardBadge } from '../detail/boardBadges'
import {
  aboutWords,
  answerOf,
  defaultOrder,
  isDefaultOrder,
  moved,
  orderSentence,
  placeWords,
  rowLabel,
  rowsOf,
  pressSentence,
  triggerLabels,
  whichWord,
} from '../orderText'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { useSeatNamer } from '../../names'
import { useObjects } from '../useCombatNames'

type Move = 'up' | 'down'

/** What a row says under the name: what the trigger does, else what it waits for. */
const effectOf = (entry: TriggerEntry): string => entry.text ?? entry.when ?? ''

/** The number badges of the triggers' sources on the board, by the row they stand in; a source keeps its first. */
function badgesOf(entries: readonly TriggerEntry[], rows: readonly (readonly number[])[]): BoardBadge[] {
  const seen = new Set<number>()
  return rows.flatMap((row, place) =>
    row.flatMap((entry): BoardBadge[] => {
      const id = entries[entry]?.source.id
      if (id === undefined || seen.has(id)) return []
      seen.add(id)
      return [{ id, label: String(place + 1), tone: 'placed' }]
    }),
  )
}

/** A row's picture, name, whom it is about, how many equal triggers it holds and effect. */
function RowWords({
  source,
  name,
  effect,
  about,
  first,
  times,
}: {
  source: ObjectView | undefined
  name: string
  effect: string
  about: string
  first: boolean
  times: number
}) {
  // The row's click picks its place; its source is read as any card is.
  const { onFocus: _focus, onBlur: _blur, onClick: _click, ...look } = usePreviewHandlers(source?.id ?? -1)
  return (
    <>
      <span {...look}>
        <ArtDisc object={source} name={name} className="size-8 rounded-md" />
      </span>
      <span className="grid min-w-0">
        <span className="flex min-w-0 flex-wrap items-center gap-x-1.5 text-[0.8125rem] leading-[1.125rem] font-semibold">
          <span className="max-w-full truncate">{name}</span>
          {about === '' ? null : (
            <span data-slot="about" className="font-normal text-muted-foreground">
              {about}
            </span>
          )}
          {times === 1 ? null : (
            <span data-slot="times" className="shrink-0 tabular-nums">
              ×{times}
            </span>
          )}
          {first ? (
            <em
              data-slot="first-tag"
              className="shrink-0 rounded-full bg-turn-you px-1.5 text-xs leading-4 font-bold tracking-wider text-on-turn-you uppercase not-italic"
            >
              first
            </em>
          ) : null}
        </span>
        {effect === '' ? null : (
          <span className="line-clamp-2 text-xs leading-4 text-muted-foreground">
            <RulesText text={effect} />
          </span>
        )}
      </span>
    </>
  )
}

/**
 * OrderTriggers: the triggers are rows of the Stack column in the order they resolve, the top one first, each with its
 * number, its source's picture and name and what it does, equal ones next to each other as one row with their count, with the engine's own order (the last to trigger resolves
 * first) in place. With a mouse a row is dragged or moved by its arrows, which keep focus; on a touch screen the rows
 * stand still and are pressed in the order they should resolve: the ones pressed take the first numbers, the others
 * keep their order behind them. The band holds Default order and Confirm order, which sends the list as the order they
 * go on the stack. The sources carry the same numbers on the board. "Always use this order" asks the server to put the same set of triggers on in the
 * confirmed order for the rest of the game, unasked.
 */
export const OrderTriggersPrompt: PromptComponent<'OrderTriggers'> = ({ options }) => {
  const { answer } = usePrompt()
  const { session } = useGame()
  const touch = useCoarsePointer()
  const readKey = useReadKey()
  const [always, setAlways] = useState(false)
  const entries = options.triggers
  const count = entries.length
  const sources = useObjects(useMemo(() => entries.map((entry) => entry.source.id), [entries]))
  // A token that died is no longer on the table; the log still knows what it was.
  const logged = usePlay(
    useShallow((state) => entries.map((entry): string | undefined => state.logNames[entry.source.id])),
  )
  const names = useMemo(() => sources.map((source, at) => source?.name || logged[at]), [sources, logged])
  const seatName = useSeatNamer()
  // Whom each trigger is about, where its words alone do not tell it from another.
  const about = useMemo(() => aboutWords(entries, names, seatName), [entries, names, seatName])
  const labels = useMemo(() => triggerLabels(entries, names, about), [entries, names, about])
  // A rule keys each trigger by its source's name, so it is offered only when every source has one.
  const keyed = orderRule(entries, names, defaultOrder(count)) !== null
  // The trigger at each place of the list, by its index among the options.
  const [shown, setShown] = useState<readonly number[]>(() => defaultOrder(count))
  // On touch: the triggers pressed so far, which resolve first in this order.
  const [picks, setPicks] = useState<readonly number[]>([])
  // Equal triggers next to each other are one row until the player wants each alone.
  const [apart, setApart] = useState(false)
  const rowsNow = (list: readonly number[], alone = apart): number[][] => rowsOf(list, entries, names, alone)
  const [note, setNote] = useState<string | null>(null)
  const [dragged, setDragged] = useState<number | null>(null)
  const pressed = useRef<{ entry: number; move: Move } | null>(null)

  const move = (place: number, by: -1 | 1): void => {
    const rows = rowsNow(shown)
    const row = rows[place]
    const entry = row?.[0]
    if (row === undefined || entry === undefined) return
    const next = moved(rows, place, by).flat()
    const joined = rowsNow(next)
    const to = joined.findIndex((other) => other.includes(entry))
    pressed.current = { entry: joined[to]?.[0] ?? entry, move: by === -1 ? 'up' : 'down' }
    setShown(next)
    setNote(`${rowLabel(labels[entry] ?? 'The trigger', row.length)} is ${placeWords(to, joined.length)}.`)
  }
  /** Drops the dragged trigger at `place`, the others closing up. */
  const drop = (place: number): void => {
    if (dragged === null) return
    const rows = rowsNow(shown)
    const from = rows.findIndex((row) => row.includes(dragged))
    const row = rows[from]
    setDragged(null)
    if (row === undefined || from === place) return
    const left = rows.filter((other) => other !== row)
    left.splice(place, 0, row)
    const next = left.flat()
    const joined = rowsNow(next)
    const to = joined.findIndex((other) => other.includes(dragged))
    setShown(next)
    setNote(`${rowLabel(labels[dragged] ?? 'The trigger', row.length)} is ${placeWords(to, joined.length)}.`)
  }
  // A moved row is a new place in the page, which can drop focus; it goes back to the button just pressed. A button at
  // an end stays focusable (it only reads as unavailable), so pressing it again changes nothing instead of sending the
  // trigger back the other way.
  useEffect(() => {
    const last = pressed.current
    pressed.current = null
    if (last === null) return
    document
      .querySelector<HTMLButtonElement>(`button[data-entry="${last.entry}"][data-move="${last.move}"]`)
      ?.focus()
  }, [shown])

  const pick = (row: readonly number[]): void =>
    setPicks((now) =>
      row.some((entry) => now.includes(entry))
        ? now.filter((other) => !row.includes(other))
        : [...now, ...row],
    )
  const order = useMemo(
    () => (touch ? [...picks, ...defaultOrder(count).filter((entry) => !picks.includes(entry))] : shown),
    [touch, picks, shown, count],
  )
  // The rows as drawn: on touch they stand still in the default order while their numbers follow `order`.
  const drawn = useMemo(
    () => rowsOf(touch ? defaultOrder(count) : shown, entries, names, apart),
    [touch, count, shown, entries, names, apart],
  )
  const ranked = useMemo(
    () => [...drawn].sort((a, b) => order.indexOf(a[0] ?? 0) - order.indexOf(b[0] ?? 0)),
    [drawn, order],
  )
  const equal = apart || drawn.length < count
  // What triggered them all, when it is one object: it carries its badge on the board and leads the band.
  const cause = entries.every((entry) => entry.cause === entries[0]?.cause) ? entries[0]?.cause : undefined
  const [causeObject] = useObjects(useMemo(() => (cause === undefined ? [] : [cause]), [cause]))
  const entered = entries.some((entry) => (entry.when ?? '').includes(' enters'))
  useEffect(() => {
    publishBadges([
      ...badgesOf(entries, ranked),
      ...(cause === undefined
        ? []
        : [{ id: cause, label: entered ? 'just entered' : 'cause', tone: 'cause' as const }]),
    ])
  }, [entries, ranked, cause, entered])
  useEffect(() => () => publishBadges([]), [])

  const confirm = (): void => {
    const sent = answerOf(order)
    const rule = always ? orderRule(entries, names, sent) : null
    if (rule !== null) session.autoSkip(rule)
    answer({ OrderTriggers: sent })
  }

  const rows = touch ? (
    <ol
      aria-label="Your triggers; press them in the order they should resolve"
      data-slot="trigger-order"
      data-mode="press"
      className="grid list-none gap-1.5"
    >
      {drawn.map((row) => {
        const index = row[0] ?? 0
        const entry = entries[index]
        const place = ranked.indexOf(row)
        const picked = picks.includes(index)
        const label = rowLabel(labels[index] ?? 'A trigger', row.length)
        const name = names[index] ?? 'A card'
        return (
          <li key={index}>
            <button
              type="button"
              data-slot="trigger-row"
              data-entry={index}
              data-interactive=""
              data-picked={picked || undefined}
              aria-pressed={picked}
              aria-label={`${label}, resolves ${whichWord(place, drawn.length)}`}
              className="detail-row outline-offset-2 outline-primary focus-visible:outline-2"
              onClick={() => pick(row)}
              onKeyDown={readKey(sources[index]?.id)}
              {...lightHandlers(sources[index]?.id)}
            >
              <span className="detail-number" data-tone={picked ? 'placed' : 'open'}>
                {place + 1}
              </span>
              <RowWords
                source={sources[index]}
                name={name}
                effect={entry === undefined ? '' : effectOf(entry)}
                about={about[index] ?? ''}
                first={place === 0}
                times={row.length}
              />
              <span />
            </button>
          </li>
        )
      })}
    </ol>
  ) : (
    <ol
      aria-label="Your triggers, the one that resolves first on top"
      data-slot="trigger-order"
      data-mode="move"
      className="grid list-none gap-1.5"
    >
      {drawn.map((row, place) => {
        const entry = row[0] ?? 0
        const label = rowLabel(labels[entry] ?? 'A trigger', row.length)
        const name = names[entry] ?? 'A card'
        const one = entries[entry]
        return (
          <li
            key={entry}
            draggable
            data-slot="trigger-row"
            data-entry={entry}
            data-interactive=""
            data-dragging={dragged === entry || undefined}
            className="detail-row cursor-grab"
            onKeyDown={readKey(sources[entry]?.id)}
            onDragStart={(event) => {
              event.dataTransfer.effectAllowed = 'move'
              event.dataTransfer.setData('text/plain', String(entry))
              setDragged(entry)
            }}
            onDragEnd={() => setDragged(null)}
            onDragOver={(event) => {
              if (dragged !== null) event.preventDefault()
            }}
            onDrop={(event) => {
              event.preventDefault()
              drop(place)
            }}
            {...lightHandlers(sources[entry]?.id)}
          >
            <span className="detail-number" data-tone="placed">
              <span className="sr-only">{`${place + 1}. `}</span>
              <span aria-hidden="true">{place + 1}</span>
            </span>
            <RowWords
              source={sources[entry]}
              name={name}
              effect={one === undefined ? '' : effectOf(one)}
              about={about[entry] ?? ''}
              first={place === 0}
              times={row.length}
            />
            {/* Two buttons of 24 px with one edge between them, and no more of the row's height than its words take. */}
            <span className="-my-px grid pointer-coarse:my-0 pointer-coarse:gap-0.5">
              {(['up', 'down'] as const).map((way) => {
                const end = way === 'up' ? place === 0 : place === drawn.length - 1
                return (
                  <button
                    key={way}
                    type="button"
                    data-entry={entry}
                    data-move={way}
                    aria-label={`Move ${label} ${way}`}
                    // Not `disabled`: a button that goes dead under the keyboard would drop its focus.
                    aria-disabled={end}
                    onClick={() => {
                      if (!end) move(place, way === 'up' ? -1 : 1)
                    }}
                    className="grid h-6 w-[1.875rem] place-items-center rounded-t-md border text-xs text-muted-foreground outline-offset-2 outline-primary hover:bg-accent hover:text-foreground focus-visible:z-10 focus-visible:outline-2 aria-disabled:pointer-events-none aria-disabled:opacity-30 data-[move=down]:rounded-t-none data-[move=down]:rounded-b-md data-[move=down]:border-t-0 pointer-coarse:h-8 pointer-coarse:w-11 pointer-coarse:rounded-md! pointer-coarse:border-t!"
                  >
                    <span aria-hidden="true">{way === 'up' ? '▲' : '▼'}</span>
                  </button>
                )
              })}
            </span>
          </li>
        )
      })}
    </ol>
  )

  return (
    <PromptLayout
      lead={
        causeObject === undefined ? undefined : (
          <LeadChip object={causeObject} name={causeObject.name} words={`Order ${count} triggers`} />
        )
      }
      text={touch ? pressSentence(count, picks.length) : orderSentence(count, note)}
      choices={
        <>
          {rows}
          {equal ? (
            <Button
              variant="ghost"
              size="sm"
              data-slot="equal-triggers"
              className="justify-self-start text-muted-foreground pointer-coarse:min-h-11"
              onClick={() => setApart(!apart)}
            >
              {apart ? 'Join equal triggers' : 'Show each trigger'}
            </Button>
          ) : null}
          {keyed ? (
            <label className="flex h-8 items-center gap-2 text-sm">
              <input
                type="checkbox"
                data-slot="always-order"
                className="size-4 accent-primary"
                checked={always}
                onChange={(event) => setAlways(event.target.checked)}
              />
              Always use this order
            </label>
          ) : null}
        </>
      }
    >
      <Button className="h-10 px-4" onClick={confirm}>
        Confirm order
      </Button>
      <Button
        variant="outline"
        className="h-10 px-4 disabled:invisible"
        disabled={touch ? picks.length === 0 : isDefaultOrder(shown)}
        onClick={() => {
          setPicks([])
          setShown(defaultOrder(count))
          setNote(null)
        }}
      >
        Default order
      </Button>
    </PromptLayout>
  )
}
