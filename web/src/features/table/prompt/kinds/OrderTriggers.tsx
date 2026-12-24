import { useEffect, useMemo, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { useGame } from '@/features/game/gameContext'
import type { ObjectView, TriggerEntry } from '@/protocol/generated'
import { orderRule } from '../../autoSkips'
import { RulesText } from '../../RulesText'
import { useCoarsePointer } from '../../useCoarsePointer'
import { ArtDisc, LeadChip } from '../detail/AskerChip'
import { lightHandlers, publishBadges } from '../detail/boardBadges'
import type { BoardBadge } from '../detail/boardBadges'
import {
  answerOf,
  blocksOf,
  defaultOrder,
  moved,
  orderSentence,
  placeWords,
  pressSentence,
  startOrder,
  triggerKeys,
  triggerLabels,
  whichWord,
} from '../orderText'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { useObjects } from '../useCombatNames'

type Move = 'up' | 'down'

/** What a row says under the name: what the trigger does, else what it waits for. */
const effectOf = (entry: TriggerEntry): string => entry.text ?? entry.when ?? ''

/** The number badges of the triggers' sources on the board, in the order they resolve; a source keeps its first. */
function badgesOf(entries: readonly TriggerEntry[], order: readonly number[]): BoardBadge[] {
  const seen = new Set<number>()
  return order.flatMap((entry, place): BoardBadge[] => {
    const id = entries[entry]?.source.id
    if (id === undefined || seen.has(id)) return []
    seen.add(id)
    return [{ id, label: String(place + 1), tone: 'placed' }]
  })
}

/** A row's picture, name and effect. */
function RowWords({
  source,
  name,
  effect,
  first,
  times,
}: {
  source: ObjectView | undefined
  name: string
  effect: string
  first: boolean
  /** How many equal triggers the row holds. */
  times: number
}) {
  return (
    <>
      <ArtDisc object={source} name={name} className="size-8 rounded-md" />
      <span className="grid min-w-0">
        <span className="flex min-w-0 items-center gap-1.5 text-[0.8125rem] leading-[1.125rem] font-semibold">
          <span className="truncate">{name}</span>
          {times > 1 ? (
            <span
              data-slot="trigger-times"
              className="shrink-0 text-primary tabular-nums"
            >{`×${times}`}</span>
          ) : null}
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

/** Parts a row of equal triggers, so each has a place of its own. */
function SplitButton({ label, onPart }: { label: string; onPart(): void }) {
  return (
    <Button
      size="sm"
      variant="ghost"
      aria-label={`Split ${label}`}
      className="self-center px-2 text-muted-foreground pointer-coarse:h-11"
      onClick={onPart}
    >
      Split
    </Button>
  )
}

/**
 * OrderTriggers: the triggers are rows of a window in the order they resolve, the top one first, each with its number,
 * its source's picture and name and what it does, with the engine's own order (the last to trigger resolves first) in
 * place. Equal triggers are one row with a count that moves as one, until Split parts them. With a mouse a row is
 * dragged or moved by its arrows, which keep focus; on a touch screen a press gives a row the next place and the rest
 * follow as they stand. Confirm order stands open from the start and sends the list as the order they go on the stack.
 * The sources carry the same numbers on the board. "Always use this order" asks the server to put the same set of
 * triggers on in the confirmed order for the rest of the game, unasked.
 */
export const OrderTriggersPrompt: PromptComponent<'OrderTriggers'> = ({ options }) => {
  const { answer } = usePrompt()
  const { session } = useGame()
  const touch = useCoarsePointer()
  const [always, setAlways] = useState(false)
  const entries = options.triggers
  const count = entries.length
  const sources = useObjects(useMemo(() => entries.map((entry) => entry.source.id), [entries]))
  const names = useMemo(() => sources.map((source) => source?.name), [sources])
  const labels = useMemo(() => triggerLabels(entries, names), [entries, names])
  const keys = useMemo(() => triggerKeys(entries, names), [entries, names])
  // A rule keys each trigger by its source's name, so it is offered only when every source has one.
  const keyed = orderRule(entries, names, defaultOrder(count)) !== null
  const start = useMemo(() => startOrder(keys), [keys])
  // The trigger at each place of the list, by its index among the options; null until the player moves one.
  const [arranged, setArranged] = useState<readonly number[] | null>(null)
  const shown = arranged ?? start
  // The equal triggers the player parted.
  const [split, setSplit] = useState<ReadonlySet<string>>(() => new Set())
  // On touch: the rows pressed so far by their first trigger, the first to resolve first.
  const [picks, setPicks] = useState<readonly number[]>([])
  const [note, setNote] = useState<string | null>(null)
  const [dragged, setDragged] = useState<number | null>(null)
  const pressed = useRef<{ entry: number; move: Move } | null>(null)

  const blocks = useMemo(() => blocksOf(shown, keys, split), [shown, keys, split])
  const headed = (entry: number): number[] | undefined => blocks.find((block) => block[0] === entry)
  /** A row's name for a screen reader; a row of equal triggers says how many it holds. */
  const labelOf = (block: readonly number[]): string => {
    const label = labels[block[0] ?? -1] ?? 'A trigger'
    return block.length > 1 ? `${label.replace(/ \(\d+\)$/u, '')}, ${block.length} times` : label
  }

  const move = (place: number, by: -1 | 1): void => {
    const block = blocks[place]
    if (block?.[0] === undefined) return
    pressed.current = { entry: block[0], move: by === -1 ? 'up' : 'down' }
    setArranged(moved(blocks, place, by).flat())
    setNote(`${labelOf(block)} is ${placeWords(place + by, blocks.length)}.`)
  }
  /** Drops the dragged row at `place`, the others closing up. */
  const drop = (place: number): void => {
    const block = dragged === null ? undefined : headed(dragged)
    setDragged(null)
    if (block === undefined || blocks.indexOf(block) === place) return
    setArranged(
      blocks
        .filter((other) => other !== block)
        .toSpliced(place, 0, block)
        .flat(),
    )
    setNote(`${labelOf(block)} is ${placeWords(place, blocks.length)}.`)
  }
  const part = (entry: number): void => {
    const key = keys[entry]
    if (key === undefined) return
    setSplit((now) => new Set(now).add(key))
    // A place pressed for the whole row is not one for its first trigger.
    setPicks((now) => now.filter((other) => other !== entry))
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

  // On touch the rows stay where they are: a press gives the next place, and the rest follow as they stand.
  const placed = touch
    ? [
        ...picks.flatMap((entry) => {
          const block = headed(entry)
          return block === undefined ? [] : [block]
        }),
        ...blocks.filter((block) => !picks.includes(block[0] ?? -1)),
      ]
    : blocks
  const order = placed.flat()
  const pick = (block: readonly number[]): void => {
    const entry = block[0]
    if (entry === undefined) return
    const out = picks.includes(entry)
    setPicks(out ? picks.filter((other) => other !== entry) : [...picks, entry])
    setNote(out ? null : `${labelOf(block)} is ${placeWords(picks.length, blocks.length)}.`)
  }
  // What triggered them all, when it is one object: it carries its badge on the board and leads the band.
  const cause = entries.every((entry) => entry.cause === entries[0]?.cause) ? entries[0]?.cause : undefined
  const [causeObject] = useObjects(useMemo(() => (cause === undefined ? [] : [cause]), [cause]))
  const orderKey = order.join(',')
  const entered = entries.some((entry) => (entry.when ?? '').includes(' enters'))
  useEffect(() => {
    publishBadges([
      ...badgesOf(entries, orderKey === '' ? [] : orderKey.split(',').map(Number)),
      ...(cause === undefined
        ? []
        : [{ id: cause, label: entered ? 'just entered' : 'cause', tone: 'cause' as const }]),
    ])
  }, [entries, orderKey, cause, entered])
  useEffect(() => () => publishBadges([]), [])

  const confirm = (): void => {
    const sent = answerOf(order)
    const rule = always ? orderRule(entries, names, sent) : null
    if (rule !== null) session.autoSkip(rule)
    answer({ OrderTriggers: sent })
  }

  const rows = touch ? (
    <ol
      aria-label="Your triggers; press them in the order they resolve"
      data-slot="trigger-order"
      data-mode="press"
      className="grid list-none gap-1.5"
    >
      {blocks.map((block) => {
        const head = block[0] ?? 0
        const one = entries[head]
        const picked = picks.includes(head)
        const place = placed.indexOf(block)
        const label = labelOf(block)
        return (
          <li key={head} className="flex items-stretch gap-1.5">
            <button
              type="button"
              data-slot="trigger-row"
              data-entry={head}
              data-interactive=""
              data-picked={picked || undefined}
              aria-pressed={picked}
              aria-label={
                picked
                  ? `${label}, resolves ${whichWord(place, blocks.length)}. Press to take it out.`
                  : label
              }
              className="detail-row min-w-0 flex-1 outline-offset-2 outline-primary focus-visible:outline-2"
              onClick={() => pick(block)}
              {...lightHandlers(sources[head]?.id)}
            >
              <span className="detail-number" data-tone={picked ? 'placed' : 'open'}>
                {place + 1}
              </span>
              <RowWords
                source={sources[head]}
                name={names[head] ?? 'A card'}
                effect={one === undefined ? '' : effectOf(one)}
                first={place === 0}
                times={block.length}
              />
              <span />
            </button>
            {block.length > 1 ? <SplitButton label={label} onPart={() => part(head)} /> : null}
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
      {blocks.map((block, place) => {
        const entry = block[0] ?? 0
        const label = labelOf(block)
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
              first={place === 0}
              times={block.length}
            />
            <span className="flex items-center gap-1">
              {block.length > 1 ? <SplitButton label={label} onPart={() => part(entry)} /> : null}
              <span className="grid gap-0.5">
                {(['up', 'down'] as const).map((way) => {
                  const end = way === 'up' ? place === 0 : place === blocks.length - 1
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
                      className="grid h-[1.375rem] w-[1.875rem] place-items-center rounded-md border text-xs text-muted-foreground outline-offset-2 outline-primary hover:bg-accent hover:text-foreground focus-visible:outline-2 aria-disabled:pointer-events-none aria-disabled:opacity-30 pointer-coarse:h-8 pointer-coarse:w-11"
                    >
                      <span aria-hidden="true">{way === 'up' ? '▲' : '▼'}</span>
                    </button>
                  )
                })}
              </span>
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
      text={touch ? pressSentence(count, note) : orderSentence(count, note)}
      choices={
        <>
          {rows}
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
      {order.join() === start.join() && picks.length === 0 && split.size === 0 ? null : (
        <Button
          variant="ghost"
          className="h-10 px-4"
          onClick={() => {
            setArranged(null)
            setPicks([])
            setSplit(new Set())
            setNote(null)
          }}
        >
          Default order
        </Button>
      )}
    </PromptLayout>
  )
}
