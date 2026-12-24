import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useEffect, useRef } from 'react'
import type { CSSProperties, KeyboardEvent, ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import { focusQuietly } from '../pointerRest'
import { useCoarsePointer } from '../useCoarsePointer'
import { ChoiceAnchorContext } from './choiceAnchor'
import { useOverlayRoom } from './choiceOverlay'
import { PromptCard } from './PromptCard'
import { useDefaultFocus } from './usePromptKeys'
import { trayLayout, trayPx, trayWords } from './trays'

/** The arrow keys that move the focused card toward the front (-1) or the back (1) of its tray. */
const ARROWS: Readonly<Record<string, -1 | 1>> = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }

/** One tray: its name says where its cards go. */
export interface Tray<Key extends string> {
  key: Key
  name: string
  ids: readonly ObjectId[]
  /** What the tray says while it is empty. */
  empty: string
  /** The cards lie in an order: they carry their place and can be moved within the tray. */
  ordered?: boolean
  /** The tray is where cards go to: drawn a shade darker. */
  away?: boolean
}

/** Props of `CardTrays`. */
export interface CardTraysProps<Key extends string> {
  /** The name of the trays in the page (`data-slot` `<name>-trays`, `<name>-<key>`). */
  slot: string
  trays: readonly Tray<Key>[]
  /** What a screen reader calls a card in a tray: its name, where it lies, or what the press does. */
  labelOf(id: ObjectId, tray: Key): string
  /** The name of a card, for its move buttons. */
  nameOf(id: ObjectId): string
  /** A press: the card goes to the other tray. */
  onPress(id: ObjectId): void
  /** The key that presses the card. */
  hotkeyOf?(id: ObjectId): string | undefined
  /** Moves a card within its ordered tray. */
  onMove?(id: ObjectId, by: -1 | 1): void
  /** A card is dropped into a tray, before another card or last. */
  onDrop?(id: ObjectId, tray: Key, before: ObjectId | null): void
  /** Controls under a card. */
  under?(id: ObjectId): ReactNode
}

/**
 * The trays cards are split into or put in order in, one shape for every such question (`docs/ui-design.md`, Trays): a
 * press sends a card to the other tray, last there; in an ordered tray the cards carry their place, and Alt with an
 * arrow, a drag or the arrows under a card move one. The trays keep their size however the cards are split, so nothing
 * moves but the cards.
 */
export function CardTrays<Key extends string>({
  slot,
  trays,
  labelOf,
  nameOf,
  onPress,
  hotkeyOf,
  onMove,
  onDrop,
  under,
}: CardTraysProps<Key>) {
  const room = useOverlayRoom()
  const touch = useCoarsePointer()
  const root = useRef<HTMLDivElement>(null)
  const count = new Set(trays.flatMap((tray) => tray.ids)).size
  const places = trays.some((tray) => tray.ordered)
  // On touch a press out and back gives a card any place, so the small arrows stand for a mouse only.
  const moves = under !== undefined || (onMove !== undefined && !touch && places && count > 1)
  const layout = trayLayout(room, count, trays.length, { places, moves })
  // A card that changes trays is a new element in the page, which drops focus: it goes back to what was pressed.
  const refocus = useRef<string | null>(null)
  useEffect(() => {
    const selector = refocus.current
    refocus.current = null
    if (selector !== null) focusQuietly(root.current?.querySelector<HTMLElement>(selector))
  }, [trays])
  const lead = useRef<HTMLButtonElement>(null)
  useDefaultFocus(lead)
  const first = trays.flatMap((tray) => tray.ids)[0]
  const dragged = useRef<ObjectId | null>(null)

  const press = (id: ObjectId): void => {
    refocus.current = `button[data-candidate="${id}"]`
    onPress(id)
  }
  const move = (id: ObjectId, by: -1 | 1): void => {
    refocus.current = document.activeElement?.matches('[data-move]')
      ? `button[data-card="${id}"][data-move="${by === -1 ? 'up' : 'down'}"]`
      : `button[data-candidate="${id}"]`
    onMove?.(id, by)
  }
  const drop = (tray: Key, before: ObjectId | null): void => {
    const id = dragged.current
    dragged.current = null
    if (id !== null) onDrop?.(id, tray, before)
  }
  const onKeyDown = (event: KeyboardEvent<HTMLElement>): void => {
    if (onMove === undefined || !event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const by = ARROWS[event.key]
    if (by === undefined || !(event.target instanceof Element)) return
    const raw = event.target.closest('[data-card]')?.getAttribute('data-card')
    if (raw === null || raw === undefined) return
    event.preventDefault()
    move(Number(raw), by)
  }
  return (
    <ChoiceAnchorContext value={root}>
      <div
        ref={root}
        data-slot={`${slot}-trays`}
        data-stacked={layout.stacked || undefined}
        onKeyDown={onKeyDown}
        style={{ '--overlay-card-w': `${layout.card}px`, width: layout.width } as CSSProperties}
        className={cn('mx-auto flex max-w-full gap-2', layout.stacked && 'flex-col')}
      >
        {trays.map((tray) => (
          <div
            key={tray.key}
            role="group"
            aria-label={trayWords(tray.name, tray.ids.length)}
            data-slot={`${slot}-${tray.key}`}
            onDragOver={onDrop === undefined ? undefined : (event) => event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault()
              drop(tray.key, null)
            }}
            style={layout.stacked ? undefined : { flex: `1 1 ${trayPx(tray.ids.length, layout.card)}px` }}
            className={cn(
              'flex min-w-0 flex-col gap-1 rounded-lg border border-border-strong p-1.5',
              tray.away && 'bg-muted/40',
            )}
          >
            <p aria-hidden="true" className="flex h-5 items-center gap-1.5 text-sm font-semibold">
              <span className="truncate">{tray.name}</span>
              {tray.ids.length === 0 ? null : (
                <span className="shrink-0 font-normal text-muted-foreground tabular-nums">
                  {tray.ids.length}
                </span>
              )}
            </p>
            <ol
              aria-label={tray.name}
              style={{ minHeight: layout.card * 1.4 + (places ? 18 : 0) + (moves ? 32 : 0) }}
              className="flex flex-1 list-none flex-wrap content-start gap-2"
            >
              {tray.ids.length === 0 ? (
                <li
                  data-slot="tray-empty"
                  className="grid flex-1 place-items-center rounded-md border border-dashed p-2 text-center text-xs text-muted-foreground"
                >
                  {tray.empty}
                </li>
              ) : null}
              {tray.ids.map((id, place) => (
                <li
                  key={id}
                  data-card={id}
                  draggable={onDrop !== undefined}
                  onDragStart={(event) => {
                    event.dataTransfer.setData('text/plain', String(id))
                    event.dataTransfer.effectAllowed = 'move'
                    dragged.current = id
                  }}
                  onDrop={(event) => {
                    event.preventDefault()
                    event.stopPropagation()
                    drop(tray.key, id)
                  }}
                  className={cn(
                    'flex w-(--overlay-card-w) flex-col items-center',
                    onDrop !== undefined && 'cursor-grab',
                  )}
                >
                  {places ? (
                    <span
                      aria-hidden="true"
                      data-slot="tray-place"
                      className="h-[18px] text-xs text-muted-foreground tabular-nums"
                    >
                      {tray.ordered ? place + 1 : ''}
                    </span>
                  ) : null}
                  <PromptCard
                    ref={id === first ? lead : undefined}
                    id={id}
                    label={labelOf(id, tray.key)}
                    size="normal"
                    overlay
                    chosen={undefined}
                    closed={false}
                    tabbable
                    hotkey={hotkeyOf?.(id)}
                    onPress={press}
                  />
                  {under?.(id) ??
                    (moves && tray.ordered && tray.ids.length > 1 ? (
                      <span className="flex h-8 items-end gap-1">
                        {([-1, 1] as const).map((by) => (
                          <Button
                            key={by}
                            size="icon-xs"
                            variant="ghost"
                            data-card={id}
                            data-move={by === -1 ? 'up' : 'down'}
                            aria-label={`Move ${nameOf(id)} ${by === -1 ? 'up' : 'down'}`}
                            disabled={by === -1 ? place === 0 : place === tray.ids.length - 1}
                            focusableWhenDisabled
                            onClick={() => move(id, by)}
                          >
                            {by === -1 ? (
                              <ChevronLeft aria-hidden="true" />
                            ) : (
                              <ChevronRight aria-hidden="true" />
                            )}
                          </Button>
                        ))}
                      </span>
                    ) : null)}
                </li>
              ))}
            </ol>
          </div>
        ))}
      </div>
    </ChoiceAnchorContext>
  )
}
