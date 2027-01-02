import { anchor, coachZone } from '@/features/learn/anchors'
import { Zap } from 'lucide-react'
import { memo, useContext, useLayoutEffect, useMemo, useReducer, useRef, useState } from 'react'
import type { CSSProperties, RefObject } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId } from '@/protocol/generated'
import { cn } from '@/lib/utils'
import { abilitySays, besides } from './abilitySays'
import { cardLabel, costPips } from './cardModel'
import { SymbolText } from './SymbolText'
import { SIZE } from './cardSize'
import { FxMark } from './fx/FxMark'
import { granterHolder } from './granter'
import { useCardFx, useStackGhosts } from './fx/hooks'
import { withGhosts } from './fx/ghosts'
import { StackGhostChip } from './StackGhostChip'
import { isMarkFx, NO_GHOSTS } from './fx/model'
import type { Ghost } from './fx/model'
import { ByHandMark } from './manual/ByHand'
import { ManaPips } from './ManaPips'
import { useSeatNamer, useViewerSeat } from './names'
import { SeatDot } from './PodParts'
import { seatCountOf, stackTopFirst } from './selectors'
import { SideContext } from './sideContext'
import { TopFace } from './TopFace'
import { chipsThatFit, groupStack, placeGhosts, settledFit } from './stackGroups'
import type { StackGroup } from './stackGroups'
import { AutoPassButton } from './AutoPassButton'
import { hasNoLegalTarget } from './stackTargets'
import { targetsAria, targetsLine } from './stackText'
import { useRoving } from './useRoving'
import { ownedTargets } from './stackNote'
import { useStackNoted } from './StackNote'
import { HomeSlotsContext } from './prompt/useDecisionHome'
import { usePreviewHandlers } from './usePreviewHandlers'
import { useStackEntries, useTargetNamer } from './useStackEntries'

interface ChipProps {
  group: StackGroup
  top: boolean
  tabbable: boolean
  /** Past the room of the strip: kept in place to be measured, but neither seen, heard nor reached. */
  hidden: boolean
  /** What the top ability does stands in the dock (`StackNote`), not here. */
  noted: boolean
  /** Whose the top item is is said by name: more players than two, one of whom may be off the screen. */
  named: boolean
  /** The item's targets as a short line ("Hill Giant, Bo"), "no legal target", or nothing for an item that aims at nothing. */
  aims: string
  /** What a screen reader hears after the label: ", targeting Hill Giant and Bo". */
  aria: string
  /** Everything the item aims at is gone. */
  empty: boolean
  /** The ghosts of items that left just before this one, drawn over it while they fade (`placeGhosts`). */
  ghosts: readonly Ghost[]
}

/** The width of a spell's picture on its chip, in px; the height follows the card's shape. */
export const CHIP_ART_PX = 16
const CHIP_ART = {
  '--card-w': `${CHIP_ART_PX}px`,
  '--card-h': `${Math.round((CHIP_ART_PX * 7) / 5)}px`,
} as CSSProperties

/** The most letters of a target that always stand whole on the top chip. */
const SHORT_AIM = 8

const Chip = memo(function Chip({
  group,
  top,
  tabbable,
  hidden,
  noted,
  named,
  aims,
  aria,
  empty,
  ghosts,
}: ChipProps) {
  const id = group.ids[0] ?? 0
  const count = group.ids.length
  const object = usePlay((state) => state.objectsById[id])
  const holder = usePlay((state) =>
    object?.source === undefined ? undefined : state.objectsById[object.source]?.name,
  )
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const fx = useCardFx(id)
  const handlers = usePreviewHandlers(id)
  if (object === undefined) return null
  const ability = object.kind === 'Ability'
  // An ability has no cost or types to read out; its text says what it is, and the Ring's names who bears the Ring.
  const bearer =
    object.granter === undefined || holder === undefined
      ? ''
      : `; ${granterHolder(object.granter, holder, name(object.controller))}`
  const says =
    top && !noted && ability && object.rules_text !== undefined ? abilitySays(object.rules_text) : ''
  // Spoken in the order it is read: the source, what the ability does, then what set it off.
  const spoken = says === '' ? '' : `: ${says}`
  const rest =
    object.rules_text === undefined ? '' : `${besides(object.rules_text, says)}${bearer}`.replace(/^; /u, '')
  const what = ability
    ? `Ability of ${object.name}${spoken}${rest === '' ? '' : ` (${rest})`}, controlled`
    : `${cardLabel(object, null)}, cast`
  return (
    <li
      className={cn('relative flex max-w-full shrink-0 items-center gap-1', hidden && 'invisible')}
      aria-hidden={hidden || undefined}
    >
      <button
        type="button"
        data-object-id={hidden ? undefined : id}
        data-stack-chip={hidden ? undefined : id}
        data-stack-members={hidden || count === 1 ? undefined : group.ids.join(' ')}
        data-count={count > 1 ? count : undefined}
        data-no-target={empty || undefined}
        aria-label={`${top ? 'Top of the stack: ' : ''}${what} by ${name(object.controller)}${count > 1 ? `, ${count} times` : ''}${aria}`}
        tabIndex={tabbable && !hidden ? 0 : -1}
        {...(hidden ? {} : handlers)}
        className={cn(
          'relative hit-area flex h-7 min-w-0 items-center gap-1.5 rounded-md border bg-background pr-2 pl-1 text-sm font-medium outline-offset-2 outline-primary focus-visible:outline-2 max-sm:h-6',
          // Staging: the newest item is the focus, raised and ringed; the ones under it step back a little.
          top
            ? cn(
                'fx-stage-top border-primary',
                says === '' && !named ? 'max-w-[min(18rem,100%)]' : 'max-w-[min(40rem,100%)]',
              )
            : 'max-w-[min(12rem,100%)] opacity-80 hover:opacity-100 focus-visible:opacity-100',
          empty && 'border-dashed',
        )}
      >
        {top ? <SeatDot seat={object.controller} /> : null}
        {top && named ? (
          <span data-slot="chip-who" aria-hidden="true" className="max-w-20 shrink-0 truncate font-semibold">
            {object.controller === viewer ? 'You' : name(object.controller)}:
          </span>
        ) : null}
        {ability ? (
          <Zap aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />
        ) : (
          // The spell's picture, so the stack reads as cards at a glance; the name beside it says the same in words.
          <span
            data-slot="chip-art"
            aria-hidden="true"
            style={CHIP_ART}
            className="pointer-events-none relative grid h-(--card-h) w-(--card-w) shrink-0 overflow-hidden rounded-sm"
          >
            <TopFace id={id} width={CHIP_ART_PX} />
          </span>
        )}
        <span className={cn('truncate', says !== '' && 'min-w-12')}>{object.name}</span>
        {/* The row draws no space; without it a speech program reads the name and the first word as one. */}{' '}
        {says === '' ? null : (
          <span
            data-slot="chip-says"
            aria-hidden="true"
            title={says}
            // Words that start at all have room for a readable start; a shorter line stays whole.
            className={cn(
              'shrink-[400] truncate font-normal',
              says.length > SHORT_AIM ? 'min-w-16' : 'min-w-0',
            )}
          >
            <SymbolText text={says} />
          </span>
        )}
        {count > 1 ? (
          <span
            data-slot="chip-count"
            aria-hidden="true"
            className="shrink-0 rounded-sm bg-muted px-1 text-xs font-semibold tabular-nums"
          >
            ×{count}
          </span>
        ) : null}
        <ByHandMark object={object} spot="chip" compact text="text-xs" />
        {object.mana_cost === null ? null : (
          <ManaPips
            pips={costPips(object.mana_cost)}
            sizeClass={SIZE.compact.pip}
            label="Mana cost"
            className="shrink-0 flex-nowrap"
          />
        )}
        {fx.map((entry) =>
          isMarkFx(entry.kind) ? <FxMark key={entry.token} kind={entry.kind} inline /> : null,
        )}
        {top && aims !== '' ? (
          <span
            data-slot="chip-targets"
            aria-hidden="true"
            // What it targets, which its arrow shows too, gives way before its name does. Where a readable start
            // does not fit, its words fall to a second line, which is not seen; a short name stays whole.
            className={cn(
              'flex h-4 min-w-0 flex-wrap overflow-hidden text-xs font-normal',
              aims.length > SHORT_AIM ? 'shrink-[400]' : 'shrink-0',
              // Beside the words of an ability, which are cut anyway, a long target keeps its start in view.
              aims.length > SHORT_AIM && says !== '' && 'min-w-16',
            )}
          >
            <span className="h-4 w-0" />
            <span
              className={cn(
                'min-w-0 grow truncate leading-4',
                aims.length > SHORT_AIM && 'basis-14',
                empty ? 'text-destructive' : 'text-muted-foreground',
              )}
            >
              → {aims}
            </span>
          </span>
        ) : null}
      </button>
      {/* Hidden, the chip keeps this button too: a chip has one box on show and folded, so folding frees no room. */}
      {top ? <AutoPassButton object={object} compact /> : null}
      {ghosts.map((ghost) => (
        <StackGhostChip key={ghost.token} ghost={ghost} over />
      ))}
    </li>
  )
})

/**
 * How many children of `list` fit its width, or its height where it stands as a column, from their boxes on screen.
 * The room is the list's as it is without the "+N more" button `more`: where the button shows, its room (the gap
 * before it included) counts as the list's. The chips keep the room of the button with its widest count (`most`) in
 * `button`, also while it does not show, so the answer depends neither on whether it shows nor on the count it shows.
 */
function fitOf(list: HTMLElement, more: HTMLElement | null, button: RefObject<number>, most: number): number {
  const column = getComputedStyle(list).flexDirection === 'column'
  const box = list.getBoundingClientRect()
  const ends = [...list.children].map((child) => {
    const own = child.getBoundingClientRect()
    return column ? own.bottom - box.top : own.right - box.left
  })
  let room = column ? list.clientHeight : list.clientWidth
  if (more !== null) {
    const own = more.getBoundingClientRect()
    const line = getComputedStyle(more.parentElement ?? more)
    const gap = Number.parseFloat(column ? line.rowGap : line.columnGap) || 0
    const size = (column ? own.height : own.width) + gap
    room += size
    button.current = column ? size : size + shortOfWidest(more, most)
  }
  return chipsThatFit(ends, room, button.current)
}

/** How much wider the count of `more` draws with as many digits as `most`: every digit is one width (`tabular-nums`). */
function shortOfWidest(more: HTMLElement, most: number): number {
  const count = more.querySelector('[data-slot="stack-more-count"]')
  const digits = count?.textContent?.length ?? 0
  if (count === null || digits === 0) return 0
  return Math.max(0, String(most).length - digits) * (count.getBoundingClientRect().width / digits)
}

/** The counts a burst of renders drew for one list of items. */
interface Burst {
  /** The items, top first, by their keys. */
  items: string
  /** The counts drawn for them. */
  counts: Set<number>
}

/**
 * The counts drawn in this burst of renders of the same `items`, forgotten a microtask after it: a layout effect's
 * update draws again before anything else runs, so one burst is one layout measured again and again.
 */
function burstOf(tried: RefObject<Burst | null>, items: string): Set<number> {
  if (tried.current !== null && tried.current.items === items) return tried.current.counts
  const fresh: Burst = { items, counts: new Set<number>() }
  tried.current = fresh
  queueMicrotask(() => {
    if (tried.current === fresh) tried.current = null
  })
  return fresh.counts
}

/** An item of the strip by its key: a chip by its object, a ghost by its token. */
const itemKey = (item: ObjectId | Ghost): string =>
  typeof item === 'number' ? String(item) : `ghost:${item.token}`

/**
 * How many of the `items` drawn as children of `list` fit its width, measured after every change and resize; all of
 * them where there is no layout (a test). The count depends neither on whether the "+N more" button `more` shows nor
 * on its count, `most` at the widest (`fitOf`); two counts that still measure each other for the same items (a layout
 * this cannot see) settle on the smaller.
 */
function useFitCount(
  list: RefObject<HTMLOListElement | null>,
  more: RefObject<HTMLButtonElement | null>,
  items: readonly (ObjectId | Ghost)[],
  most: number,
): number {
  const [fit, setFit] = useState(items.length)
  const [resized, remeasure] = useReducer((count: number) => count + 1, 0)
  const button = useRef(0)
  const tried = useRef<Burst | null>(null)
  const drawn = Math.min(fit, items.length)
  const key = items.map(itemKey).join(' ')
  const measured = useRef('')
  // A chip changes width with its words and marks, so a draw that changed any of them measures again; one that did not
  // (a card changed elsewhere) would lay the whole table out for the same answer. Only a new count is set: setting the
  // same one still costs the table a second commit.
  // oxlint-disable-next-line react-hooks/exhaustive-deps -- looks at what every render drew, see above
  useLayoutEffect(() => {
    const element = list.current
    if (element === null) return
    const signs = [element, more.current].map(
      (part) => `${part?.textContent}|${part?.getElementsByTagName('*').length}`,
    )
    const drawing = [key, drawn, most, resized, ...signs].join('\n')
    if (drawing === measured.current) return
    measured.current = drawing
    const next = settledFit(drawn, fitOf(element, more.current, button, most), burstOf(tried, key))
    if (next !== drawn) setFit(next)
  })
  const shown = items.length > 0
  useLayoutEffect(() => {
    const element = list.current
    if (!shown || element === null || typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(() => remeasure())
    observer.observe(element)
    return () => observer.disconnect()
  }, [list, shown])
  return drawn
}

/**
 * The spells and abilities on the stack as chips in the shared strip, the one that resolves first leading and
 * ringed. Items next to each other that are the same ability of one source (a board of triggers) fold into one chip
 * with a count ("×6", `stackGroups.ts`). The chips that do not fit the strip give way to one "+N more" button, which
 * opens the Stack tab, so the row never scrolls or runs out of the strip; a stack that can fold says so
 * (`data-can-fold`), and the strip keeps room for the top chip and the button whether or not they fold
 * (`SharedStrip.tsx`). One tab stop, moved with the arrow keys; hover or focus previews the card. Nothing is drawn
 * while the stack is empty. The top chip names what it aims at ("→ Hill Giant") beside a dot in its controller's
 * colour and is where the arrows to the targets start; a chip that is hovered or focused draws its own arrows, and a
 * folded chip those of every item in its run (`combat/stackArrows.ts`). An ability that leaves the stack fades over the
 * chip that followed it, which keeps its place and stays on show (`placeGhosts`, `StackGhostChip`).
 */
export function StackChips() {
  const ids = usePlay(useShallow(stackTopFirst))
  const objectsById = usePlay((state) => state.objectsById)
  const groups = useMemo(() => groupStack(ids, objectsById), [ids, objectsById])
  const leaders = useMemo(() => groups.map((group) => group.ids[0] ?? 0), [groups])
  const entries = useStackEntries()
  const names = useTargetNamer()
  const ghosts = useStackGhosts()
  const placed = useMemo(() => placeGhosts(groups, ghosts), [groups, ghosts])
  // A ghost over a chip takes no room in the row: only one whose place has gone too stands in it.
  const items = withGhosts(leaders, placed.rest)
  const list = useRef<HTMLOListElement>(null)
  const more = useRef<HTMLButtonElement>(null)
  const fit = useFitCount(list, more, items, ids.length)
  const shown = new Set(items.slice(0, fit).filter((item) => typeof item === 'number'))
  const roving = useRoving(leaders.filter((id) => shown.has(id)))
  const side = useContext(SideContext)
  const small = useContext(HomeSlotsContext)?.small === true
  const noted = useStackNoted()
  const named = usePlay(seatCountOf) > 2 && small
  const viewer = useViewerSeat()
  const seatName = useSeatNamer()
  if (items.length === 0) return null
  const nextId = groups.find((group) => !shown.has(group.ids[0] ?? 0))?.ids[0]
  const next = nextId === undefined ? undefined : objectsById[nextId]?.name
  const folded = groups.filter((group) => !shown.has(group.ids[0] ?? 0)).flatMap((group) => group.ids)
  return (
    <div
      data-slot="stack-chips"
      data-can-fold={items.length > 1 || undefined}
      {...anchor('stack')}
      {...coachZone('stack')}
      className="flex min-w-0 shrink items-center gap-2"
    >
      <span
        data-slot="stack-label"
        className={cn('text-xs font-medium text-muted-foreground max-sm:sr-only', small && 'sr-only')}
      >
        Stack
      </span>
      <ol
        ref={list}
        role="list"
        aria-label="Spells on the stack, top first"
        onFocus={roving.onFocus}
        onKeyDown={roving.onKeyDown}
        // The top chip keeps its dot and picture whole however narrow the strip; its name is what gives way.
        className="flex min-w-16 items-center gap-1.5 overflow-x-clip px-1"
      >
        {items.map((item, index) => {
          if (typeof item !== 'number') return <StackGhostChip key={`ghost:${item.token}`} ghost={item} />
          const group = groups.find((candidate) => candidate.ids[0] === item)
          if (group === undefined) return null
          const entry = entries.find((candidate) => candidate.id === item)
          return (
            <Chip
              key={group.key}
              group={group}
              top={item === leaders[0]}
              tabbable={item === roving.current}
              hidden={index >= fit}
              noted={noted}
              named={named}
              aims={
                entry === undefined
                  ? ''
                  : named
                    ? ownedTargets(entry, objectsById, viewer, seatName)
                    : targetsLine(entry, names)
              }
              aria={entry === undefined ? '' : targetsAria(entry, names)}
              empty={entry !== undefined && hasNoLegalTarget(entry)}
              ghosts={placed.over.get(item) ?? NO_GHOSTS}
            />
          )
        })}
      </ol>
      {folded.length === 0 ? null : (
        <button
          ref={more}
          type="button"
          data-slot="stack-more"
          // An arrow to an item that is folded away ends here.
          data-stack-members={folded.join(' ')}
          aria-label={`${folded.length} more on the stack${next === undefined ? '' : `, next ${next}`}: open the Stack tab`}
          onClick={() => {
            if (side !== null && !(side.open && side.tab === 'stack')) side.activate('stack')
          }}
          className="relative hit-area h-7 shrink-0 pointer-coarse:min-w-11 rounded-md border border-dashed px-2 text-sm font-medium tabular-nums max-sm:h-6 text-muted-foreground outline-offset-2 outline-primary hover:text-foreground focus-visible:outline-2"
        >
          +<span data-slot="stack-more-count">{folded.length}</span>
          <span data-slot="stack-more-word"> more</span>
          {next !== undefined ? (
            <span
              data-slot="stack-more-next"
              aria-hidden="true"
              // One width for every name: which item folds must not change the room the chips are measured in.
              className="inline-block w-32 truncate text-left align-bottom max-sm:hidden @max-[50rem]/strip:hidden"
            >
              : {next}
            </span>
          ) : null}
        </button>
      )}
    </div>
  )
}
