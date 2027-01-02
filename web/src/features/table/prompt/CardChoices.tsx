import { useContext, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { CSSProperties, FocusEvent, KeyboardEvent, ReactNode, Ref } from 'react'
import type { ObjectId, ObjectView, PlayerId } from '@/protocol/generated'
import { useSeatNamer } from '../names'
import { SEAT_LIFE, SeatDot, seatHueStyle } from '../PodParts'
import { useEdgeFade } from '../useEdgeFade'
import { useWheelSideways } from '../useWheelSideways'
import { rovingTarget } from '../useRoving'
import { CardSearchField } from './CardSearchField'
import { FILTER_FROM, SEARCH_FROM, matchesFilter } from './cardsText'
import { BAND_HEAD_REM, SEARCH_ROW_REM, stripCardWidth } from './cardPrompts'
import { ChoiceAnchorContext } from './choiceAnchor'
import { useChoiceOverlay, useOverlayRoom } from './choiceOverlay'
import { inLibrary } from './lookText'
import { useDrawnCards } from './drawnCards'
import { usePickOnBoard } from './pickOnBoard'
import { PickOnBoardButton } from './PickOnBoardButton'
import { groupByController, LABEL_PX, overlayLayout, SCROLLBAR_PX } from './overlayLayout'
import type { CardGroup } from './overlayLayout'
import { PromptContext } from './PromptContext'
import { numberKey } from './choiceText'
import { useOracleTexts } from './oracleWords'
import { tileSizeFor } from './PromptCard'
import { PromptCard } from './PromptCard'
import type { PromptCardSize } from './PromptCard'
import { useRestingPreview } from './restingPreview'
import { usePromptKeys } from './usePromptKeys'
import { apartWords, equalCards, pressedOf, zoneWords } from './equalCards'
import { CHOICE_OVER, useRootMark } from '../useRootMark'
import { shownTwins, twinNumbers, twinStyle } from './twins'

/** What the search box and the players' row take of the panel, in px, for the layout to leave room for. */
const SEARCH_PX = 44
const LEAD_PX = 52
/** What Pick on board takes of the panel on a row of its own (with a search box it shares the search's row), in px. */
const HEAD_PX = 44
/** A room lower than this (a phone on its side) puts Pick on board at the end of the players' row: a row of its own would leave the cards none. */
const LOW_ROOM_PX = 300

/** How many of the whole list's cards `seat` controls; null where the list is not grouped. */
function wholeSize(whole: readonly CardGroup[], seat: PlayerId | null): number | undefined {
  return whole.find((group) => group.seat === seat)?.cards.length
}

/** A seat's name in its colour over the run of cards it controls. Decoration: each card's label names its controller. */
function GroupLabel({ seat }: { seat: PlayerId }) {
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  return (
    <div
      aria-hidden="true"
      data-slot="card-group-label"
      data-seat={seat}
      style={seatHueStyle(seat)}
      className={cn('mb-2 flex items-center gap-1.5 text-xs font-medium', SEAT_LIFE)}
    >
      <SeatDot seat={seat} />
      <span className="truncate">{seat === me ? `${seatName(seat)} (you)` : seatName(seat)}</span>
    </div>
  )
}

/** Props of `CardChoices`. */
export interface CardChoicesProps {
  /** The cards on offer, each once, in the order they are drawn. */
  cards: readonly ObjectId[]
  /** The cards of the choice so far, in the order chosen; the last one rests large at the side. */
  chosen: readonly ObjectId[]
  /** The choice is full: the cards outside it are closed. */
  closed: boolean
  /** Cards closed while the rest stay open (a second card of a name that a search takes once). */
  shut?: ReadonlySet<ObjectId>
  /** What a screen reader calls each card; two cards of one name are told apart by the caller. */
  labels: ReadonlyMap<ObjectId, string>
  /** The views of the cards on offer, for the filter by name or type line; a card the view lacks matches nothing. */
  objects: ReadonlyMap<ObjectId, ObjectView | undefined>
  /** A press on a card that is not closed. */
  onPress(id: ObjectId): void
  /** The name of the group for a screen reader. */
  label: string
  /** The keys 1 to 9 and 0 choose the first ten cards in view. */
  keys?: boolean
  /** The first card takes focus when the prompt appears. */
  focusFirst?: Ref<HTMLButtonElement>
  /** Controls drawn before the cards in the same group (a player among the targets). */
  lead?: ReactNode
  /** Controls drawn above the cards wherever they are drawn, the overlay included (the quick selection buttons). */
  quick?: ReactNode
  /**
   * What the prompt draws above the cards inside its choices, in rem (a row of quick buttons, `QUICK_ROW_REM`); the
   * band's first line and a search box are counted here. The cards have what is left of the sheet (`--choice-room`).
   */
  rest?: number
  /** A short word on some cards about the choice ("Targeted"), by id. */
  badges?: ReadonlyMap<ObjectId, string>
  /** A search of a library: the search box shows from fewer cards and takes focus when the prompt appears. */
  search?: boolean
  /**
   * The number of each card whose name another offered card shares, as the caller's labels number them; by default
   * counted over the groups of equal cards in order (`twinNumbers`).
   */
  twins?: ReadonlyMap<ObjectId, number>
  /** The choice takes one card: a press on another changes it, and a press on the chosen one takes it back. */
  single?: boolean
  /** Every card stands alone, equal or not (targets that each get a share of an amount). */
  alone?: boolean
  /** The seats whose cards stand first in a window, in order; given, also one player's cards stand under their name. */
  seats?: readonly PlayerId[]
}

/** The card a focused element belongs to, or null. */
function candidateOf(element: EventTarget | null): ObjectId | null {
  if (!(element instanceof Element)) return null
  const raw = element.closest('[data-candidate]')?.getAttribute('data-candidate')
  if (raw === null || raw === undefined || raw.trim() === '') return null
  const id = Number(raw)
  return Number.isInteger(id) ? id : null
}

/**
 * The cards a prompt offers, as pictures in a grid that scrolls inside the sheet: the one place every choice of
 * cards is drawn (the cards of a search, a discard, the targets in a graveyard or in exile). A card is a toggle; Tab
 * reaches one card, the arrow keys, Home and End move along the grid, the first ten have number keys, and a long list
 * and a search of a library get a search box over name, type line and rules text (`CardSearchField`). The card under
 * the pointer or focus is large at the side (the table's preview), and so is the last one chosen while none is
 * hovered (not on a phone, where it would cover the choice). Equal cards stand once with their count (`equalCards`): a press
 * takes one more of them until no more can be taken, and the minus at the corner, the minus key or Delete puts one back.
 */
export function CardChoices({
  cards: offered,
  chosen,
  closed,
  shut,
  labels,
  objects,
  onPress,
  label,
  keys = false,
  focusFirst,
  lead,
  quick,
  rest = 0,
  search = false,
  badges,
  twins,
  single = false,
  alone = false,
  seats,
}: CardChoicesProps) {
  // Equal cards stand once with their count; from here on a card of the list is the first of its group.
  const equal = useMemo(
    () => (alone ? offered.map((id) => ({ head: id, ids: [id] })) : equalCards(offered, objects, badges)),
    [alone, offered, objects, badges],
  )
  const groupOf = useMemo(() => new Map(equal.map((group) => [group.head, group] as const)), [equal])
  const cards = useMemo(() => equal.map((group) => group.head), [equal])
  // What a card wears or has exiled is seldom on offer itself, so its name comes from the table.
  const table = usePlay((state) => state.objectsById)
  const apart = useMemo(() => {
    const words = apartWords(equal, objects, (id) => table[id]?.name)
    for (const [id, zone] of zoneWords(cards, objects))
      words.set(id, [zone, ...(words.has(id) ? [words.get(id)] : [])].join(', '))
    return words
  }, [equal, cards, objects, table])
  const total = cards.length
  const fit = useMemo(() => stripCardWidth(total), [total])
  // Where everything stands on the table the group holds nothing, and says nothing to a screen reader.
  const bare = total === 0 && !lead
  const host = useChoiceOverlay(total)
  const name = useContext(PromptContext)?.name
  const decisionId = useContext(PromptContext)?.id
  const [filter, setFilter] = useState('')
  const filtering = total > (search ? SEARCH_FROM : FILTER_FROM)
  const views = useMemo(
    () => (filtering ? cards.map((id) => objects.get(id)) : []),
    [filtering, cards, objects],
  )
  const rules = useOracleTexts(views)
  const visible = useMemo(
    () =>
      filtering
        ? cards.filter((id) => {
            const object = objects.get(id)
            return matchesFilter(object, filter, object === undefined ? '' : rules.get(object))
          })
        : cards,
    [filtering, cards, objects, filter, rules],
  )
  // Pick on board: the overlay hides and the table's own marked cards take the presses (V, `pickOnBoard.ts`).
  const drawn = useDrawnCards(cards)
  const onBoard =
    host !== null &&
    cards.some((id) => {
      const zone = objects.get(id)?.zone
      return (drawn.has(id) && !inLibrary(zone)) || zone === 'Battlefield'
    })
  const pick = usePickOnBoard(onBoard)
  const hidden = onBoard && pick?.hidden === true
  useRootMark(CHOICE_OVER, host !== null && !hidden)
  // Twins are numbered on their pictures and on the table; the one pointed at or focused is ringed on the table.
  const numbers = useMemo(() => {
    const heads = new Set(cards)
    const given = twins === undefined ? twinNumbers(cards, objects) : twins
    return shownTwins(new Map([...given].filter(([id]) => heads.has(id))), objects)
  }, [twins, cards, objects])
  // On the table every card of a group wears the group's number.
  const tableNumbers = useMemo(
    () =>
      new Map(
        [...numbers].flatMap(([head, nth]) =>
          (groupOf.get(head)?.ids ?? [head]).map((id) => [id, nth] as const),
        ),
      ),
    [numbers, groupOf],
  )
  const [pointed, setPointed] = useState<ObjectId | null>(null)
  const style = twinStyle(tableNumbers, hidden ? null : pointed)
  const takenOf = (id: ObjectId): number =>
    (groupOf.get(id)?.ids ?? [id]).filter((card) => chosen.includes(card)).length
  const spoken = (id: ObjectId): string => {
    const count = groupOf.get(id)?.ids.length ?? 1
    const taken = takenOf(id)
    const named = labels.get(id) ?? 'A card'
    // A target's name says already where it lies.
    const more = (apart.get(id) ?? '').split(', ').filter((word) => word !== '' && !named.includes(word))
    return [
      named,
      ...more,
      ...(count > 1 ? [taken === 0 ? `${count} of them` : `${taken} of ${count} chosen`] : []),
    ].join(', ')
  }
  const press = (head: ObjectId): void => {
    const group = groupOf.get(head)
    const open = (id: ObjectId): boolean => !closed && shut?.has(id) !== true
    const id = group === undefined ? head : pressedOf(group, chosen, open, single)
    if (id !== undefined) onPress(id)
  }
  const putBack = (head: ObjectId): void => {
    const last = groupOf.get(head)?.ids.findLast((id) => chosen.includes(id))
    if (last !== undefined) onPress(last)
  }
  // In the overlay the cards stand in runs by the seat that controls them, so that order is the one keys and Tab follow.
  const room = useOverlayRoom()
  const groups = useMemo(
    () =>
      host === null
        ? [{ seat: null, cards: [...visible] }]
        : groupByController(visible, cards, objects, seats),
    [host, visible, cards, objects, seats],
  )
  const shown = useMemo(() => groups.flatMap((group) => group.cards), [groups])
  // The panel is laid out for the whole list, so it keeps its size while a search narrows the cards in it.
  const whole = useMemo(
    () => (host === null ? [] : groupByController(cards, cards, objects, seats)),
    [host, cards, objects, seats],
  )
  const headShared = onBoard && !filtering && lead !== undefined && lead !== null && room.height < LOW_ROOM_PX
  const layout = useMemo(
    () =>
      host === null
        ? null
        : overlayLayout(
            room,
            whole.map((group) => group.cards.length),
            (filtering ? SEARCH_PX : 0) +
              (lead === undefined || lead === null ? 0 : LEAD_PX) +
              (onBoard && !filtering && !headShared ? HEAD_PX : 0) +
              // One player's cards under their name: the layout counts the names of two players and more.
              (whole.length === 1 && whole[0]?.seat !== null ? LABEL_PX : 0),
          ),
    [host, room, whole, filtering, lead, onBoard, headShared],
  )
  const hiddenChosen = useMemo(() => {
    const seen = new Set(visible.flatMap((head) => groupOf.get(head)?.ids ?? [head]))
    return chosen.filter((id) => !seen.has(id)).length
  }, [visible, groupOf, chosen])
  // Tab reaches one card of the list (the last one focused, else the first); the arrow keys move along it.
  const [last, setLast] = useState<ObjectId | null>(null)
  const current = last !== null && shown.includes(last) ? last : (shown[0] ?? null)
  const root = useRef<HTMLDivElement>(null)
  const row = useRef<HTMLDivElement>(null)
  useEdgeFade(row)
  useWheelSideways(row)
  const { restore } = useRestingPreview(chosen, root)

  const onFocus = (event: FocusEvent<HTMLElement>): void => {
    const id = candidateOf(event.target)
    if (id !== null) {
      setLast(id)
      setPointed(id)
    }
  }
  const onBlur = (event: FocusEvent<HTMLElement>): void => {
    // Focus that stays inside the grid is a move to another card, which shows itself.
    if (!event.currentTarget.contains(event.relatedTarget)) {
      restore()
      setPointed(null)
    }
  }
  const onKeyDown = (event: KeyboardEvent<HTMLElement>): void => {
    if (event.altKey || event.ctrlKey || event.metaKey) return
    const at = candidateOf(event.target)
    if (at !== null && (event.key === '-' || event.key === 'Delete') && takenOf(at) > 0) {
      event.preventDefault()
      putBack(at)
      return
    }
    const buttons = [...event.currentTarget.querySelectorAll<HTMLElement>('button[data-candidate]')]
    const index = buttons.findIndex((card) => card === document.activeElement)
    const to = rovingTarget(event.key, Math.max(index, 0), buttons.length)
    if (index < 0 || to === null) return
    event.preventDefault()
    buttons[to]?.focus()
  }
  const numbered = shown.slice(0, 10).map((id, place) => [numberKey(place) ?? '', () => press(id)] as const)
  usePromptKeys(keys ? Object.fromEntries(numbered) : {}, keys && !hidden)
  const pressKey = (digit: string): boolean => {
    const at = numbered.find(([key]) => key === digit)
    at?.[1]()
    return at !== undefined
  }

  // The strip draws a long list compact; the overlay draws whole cards at the width its layout picked.
  const size: PromptCardSize = host === null ? tileSizeFor(total) : 'normal'
  const card = (id: ObjectId, place: number) => {
    const key = keys ? numberKey(place) : undefined
    const count = groupOf.get(id)?.ids.length ?? 1
    const taken = takenOf(id)
    const shutAll = (groupOf.get(id)?.ids ?? [id]).every(
      (card) => shut?.has(card) === true || chosen.includes(card),
    )
    return (
      <PromptCard
        key={id}
        ref={place === 0 ? focusFirst : undefined}
        id={id}
        label={spoken(id)}
        twin={numbers.get(id)}
        size={size}
        overlay={host !== null}
        badge={badges?.get(id)}
        count={count}
        taken={taken}
        apart={apart.get(id)}
        onLess={count > 1 && !single ? () => putBack(id) : undefined}
        chosen={taken > 0}
        closed={(closed || shutAll) && taken === 0}
        tabbable={id === current}
        hotkey={key}
        onPress={press}
      />
    )
  }
  const toggle = onBoard && pick !== null && !hidden ? <PickOnBoardButton pick={pick} /> : null
  const searchField = filtering ? (
    <CardSearchField
      value={filter}
      onChange={setFilter}
      shown={visible.length}
      total={total}
      hiddenChosen={hiddenChosen}
      onDigit={keys ? (digit) => pressKey(digit) : undefined}
      onLeave={() => root.current?.querySelector<HTMLElement>('button[data-candidate]')?.focus()}
      focusOnOpen={search}
      className={host === null ? 'min-w-48 flex-1 basis-48' : toggle === null ? 'shrink-0' : 'min-w-0 flex-1'}
    />
  ) : null
  let place = 0
  const body = (
    <ChoiceAnchorContext value={root}>
      {style === '' ? null : <style data-slot="twin-style">{style}</style>}
      {quick}
      {toggle === null ? (
        searchField
      ) : (
        // Pick on board stands at the end of the search's row, or on a row of its own over the cards.
        <div
          data-slot="choice-head"
          data-shared={headShared || undefined}
          className={cn(
            'flex min-w-0 shrink-0 items-center justify-end gap-2',
            headShared && 'relative z-10 -mb-13 self-end',
          )}
        >
          {searchField}
          {toggle}
        </div>
      )}
      <div
        ref={root}
        role={bare ? undefined : 'group'}
        aria-label={bare ? undefined : label}
        data-slot="card-choices"
        data-size={size}
        data-overlay={host !== null || undefined}
        onFocus={onFocus}
        onBlur={onBlur}
        // A pointer that leaves a card for the gap or the edge gives the preview back to the chosen card.
        onPointerOut={restore}
        onPointerOver={(event) => setPointed(candidateOf(event.target))}
        onPointerLeave={() => setPointed(null)}
        onKeyDown={onKeyDown}
        style={
          host === null
            ? ({
                '--choice-room': `max(6rem, calc(var(--sheet-max, 20rem) - ${BAND_HEAD_REM + rest + (filtering ? SEARCH_ROW_REM : 0)}rem))`,
              } as CSSProperties)
            : undefined
        }
        className={cn(
          host === null
            ? // In the strip the players stand in columns before the cards, as high as their line (`promptBand.css`).
              'flex max-w-full min-w-0 basis-full items-center gap-3'
            : 'flex max-h-full min-h-0 min-w-0 flex-col gap-2 [&>[data-slot=player-targets]]:border-b [&>[data-slot=player-targets]]:pb-2',
          headShared && '[&>[data-slot=player-targets]]:pe-40',
        )}
      >
        {lead}
        {/*
          In the sheet, which is at most `--sheet-max` high, what the sentence, the buttons and the clock leave is the
          cards' (`--choice-room`): they stand whole in one row, from nine cards in two where that makes them larger,
          as large as that room and the row's width allow (`--choice-fit`), so no card is cut or scrolled away. In the
          overlay the cards stand in a grid of the columns and width the layout picked, a run per seat where several
          control cards, and the grid alone scrolls when it must, under the search box and the players.
        */}
        <div
          ref={row}
          data-slot="card-row"
          data-keep-clear="choices"
          data-columns={layout?.columns}
          data-card-width={layout?.card}
          data-scrolls={layout?.scrolls || undefined}
          style={
            layout === null
              ? ({
                  '--choice-fit': fit,
                } as CSSProperties)
              : ({
                  '--overlay-card-w': `${layout.card}px`,
                  width: layout.width + 12 + SCROLLBAR_PX,
                } as CSSProperties)
          }
          className={cn(
            'gap-2 p-1.5',
            layout === null
              ? 'flex max-w-full min-w-0 flex-1 flex-wrap items-start justify-start overflow-x-auto overflow-y-hidden [container-type:inline-size] [scrollbar-width:thin]'
              : 'fade-scroll flex min-h-0 max-w-full flex-wrap content-start justify-center gap-x-4 gap-y-4',
          )}
        >
          {groups.map((group) => {
            const cards = group.cards.map((id) => card(id, place++))
            if (layout === null) return cards
            // A block keeps the columns the whole list gave it, so a search that thins it does not move the rest.
            const columns = Math.min(layout.columns, wholeSize(whole, group.seat) ?? group.cards.length)
            return (
              <div key={group.seat ?? 'all'} data-slot="card-group" data-seat={group.seat ?? undefined}>
                {group.seat === null ? null : <GroupLabel seat={group.seat} />}
                <div
                  className="grid gap-2"
                  style={{ gridTemplateColumns: `repeat(${columns}, ${layout.card}px)` }}
                >
                  {cards}
                </div>
              </div>
            )
          })}
          {visible.length === 0 && total > 0 ? (
            <p data-slot="no-match" className="col-span-full p-2 text-sm text-muted-foreground">
              {`No card has “${filter.trim()}” in its name, type or text.`}
            </p>
          ) : null}
        </div>
      </div>
    </ChoiceAnchorContext>
  )
  if (host === null) return body
  // The overlay is the prompt's too: it carries the decision, so what finds a prompt's cards finds them here.
  return createPortal(
    <div
      data-slot="choice-overlay"
      data-decision={name}
      data-decision-id={decisionId}
      data-peek={hidden || undefined}
      // Hidden, not unmounted: the search and the place of the focus come back with Show choices.
      hidden={hidden}
      className={cn(
        'plaque flex min-h-0 w-fit min-w-[min(100%,22rem)] flex-col gap-2 rounded-xl border-2 border-brass p-3 shadow-e3',
        room.phone ? 'max-h-full max-w-full' : 'max-h-[80%] max-w-[80%]',
      )}
    >
      {body}
    </div>,
    host,
  )
}
