import { useEffect, useId, useRef } from 'react'
import type { CSSProperties, KeyboardEvent } from 'react'
import { createPortal } from 'react-dom'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import type { MenuTarget } from '../manual/menuStore'
import { containerOf, useReturnFocus } from '../manual/popup'
import { roomTitle } from '../rooms'
import { useDoors } from '../useDoors'
import { toldPlay } from './activations'
import type { Blocked, Play } from './activations'
import { SymbolText } from '../SymbolText'
import { numberKey } from './choiceText'
import { KeyHint } from './KeyHint'
import { useOracleText } from './oracleWords'
import { useBoxAt } from './useBoxAt'

/** Props of `AbilityChooser`. */
export interface AbilityChooserProps {
  /** The card and the corner it opens at; its element gets the focus back when the chooser goes. */
  target: MenuTarget
  /** What the card can do, two or more. */
  plays: readonly Play[]
  /** The abilities it cannot use now, each with why: drawn as disabled lines under the plays. */
  blocked?: readonly Blocked[]
  onPick(play: Play): void
  onClose(): void
}

const items = (panel: HTMLElement): HTMLElement[] => [
  ...panel.querySelectorAll<HTMLElement>('[role="menuitem"]'),
]

/**
 * Which play a card with several should make: a menu at the card, off the card and the pass buttons (`useBoxAt`). Focus
 * moves to the first line on open and back to the card on close; the number keys pick a line, arrows, Home and End move
 * along them, Back, Escape, Tab and a press outside close it. It draws inside the dialog its card sits in (a zone's list), else on the page.
 */
export function AbilityChooser({ target, plays, blocked = [], onPick, onClose }: AbilityChooserProps) {
  const panel = useRef<HTMLDivElement>(null)
  const idBase = useId()
  const object = usePlay((state) => state.objectsById[target.id])
  const rules = useOracleText(object)
  const name = roomTitle(object?.name ?? 'the card', useDoors(object))
  useReturnFocus(target)
  useBoxAt(panel, () => target.opener, target)
  useEffect(() => {
    const element = panel.current
    if (element !== null) items(element)[0]?.focus({ preventScroll: true })
  }, [])
  // A press on the card itself is the card's own click (it closes the chooser), so only the rest of the page closes it.
  useEffect(() => {
    const away = (event: PointerEvent): void => {
      const { opener } = target
      const inside = event.target instanceof Node && panel.current?.contains(event.target) === true
      const onCard = event.target instanceof Node && opener?.contains(event.target) === true
      if (!inside && !onCard) onClose()
    }
    document.addEventListener('pointerdown', away, true)
    return () => document.removeEventListener('pointerdown', away, true)
  }, [target, onClose])

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    event.stopPropagation()
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault()
      onClose()
      return
    }
    const picked = plays.find((_, place) => numberKey(place) === event.key)
    if (picked !== undefined && !event.repeat && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault()
      onPick(picked)
      return
    }
    const lines = items(event.currentTarget)
    const at = lines.indexOf(document.activeElement as HTMLElement)
    const next =
      event.key === 'ArrowDown'
        ? (at + 1) % lines.length
        : event.key === 'ArrowUp'
          ? (at - 1 + lines.length) % lines.length
          : event.key === 'Home'
            ? 0
            : event.key === 'End'
              ? lines.length - 1
              : -1
    if (next < 0) return
    event.preventDefault()
    lines[next]?.focus({ preventScroll: true })
  }

  return createPortal(
    <div
      ref={panel}
      data-slot="ability-chooser"
      data-card={target.id}
      onKeyDown={onKeyDown}
      style={{ '--mx': `${target.x}px`, '--my': `${target.y}px` } as CSSProperties}
      className="fixed z-[70] flex max-h-[min(36rem,calc(100dvh-1rem))] w-80 max-w-[calc(100vw-1rem)] flex-col overflow-hidden rounded-lg border bg-popover text-popover-foreground shadow-e2 max-sm:inset-x-2 max-sm:bottom-2 max-sm:w-auto max-sm:max-h-[72dvh] sm:top-(--my) sm:left-(--mx)"
    >
      <div className="flex items-center gap-2 border-b py-1.5 pr-2 pl-3">
        <div className="grid min-w-0 flex-1 gap-0.5">
          <p className="truncate text-sm font-medium">{name}</p>
          <p className="text-xs text-muted-foreground">Choose what to do</p>
        </div>
        <Button
          size="sm"
          variant="ghost"
          tabIndex={-1}
          data-slot="chooser-back"
          aria-keyshortcuts="Escape"
          className="pointer-coarse:h-11 pointer-coarse:px-4"
          onClick={onClose}
        >
          Back
        </Button>
      </div>
      <div
        role="menu"
        aria-label={`What to do with ${name}`}
        className="grid min-h-0 gap-1 overflow-y-auto overscroll-contain p-2"
      >
        {plays
          .map((one) => toldPlay(one, rules))
          .map((play, place) => (
            <button
              key={play.key}
              type="button"
              role="menuitem"
              tabIndex={-1}
              aria-label={play.words}
              aria-describedby={play.detail === undefined ? undefined : `${idBase}-${play.key}`}
              data-play={play.key}
              onClick={() => onPick(play)}
              aria-keyshortcuts={numberKey(place)}
              className="flex min-h-9 w-full min-w-0 items-center gap-2 rounded-md border px-2 py-1.5 text-left text-sm outline-none select-none hover:bg-accent hover:text-accent-foreground focus-visible:border-primary focus-visible:bg-accent focus-visible:text-accent-foreground pointer-coarse:min-h-11"
            >
              {numberKey(place) === undefined ? null : <KeyHint>{numberKey(place) ?? ''}</KeyHint>}
              <span className="flex min-w-0 flex-col">
                <span className="break-words">
                  <SymbolText text={play.label} />
                </span>
                {play.detail === undefined ? null : (
                  <span id={`${idBase}-${play.key}`} className="text-xs break-words text-muted-foreground">
                    <SymbolText text={play.detail} />
                  </span>
                )}
              </span>
            </button>
          ))}
        {blocked.map((line) => (
          <div
            key={`blocked-${line.key}`}
            role="menuitem"
            tabIndex={-1}
            aria-disabled="true"
            aria-label={`${line.label}, not now: ${line.line}`}
            data-blocked={line.key}
            className="flex w-full min-w-0 flex-col rounded-md px-3 py-1.5 text-left text-sm outline-none select-none focus-visible:bg-accent pointer-coarse:min-h-11 pointer-coarse:justify-center"
          >
            <span className="break-words text-muted-foreground">
              <SymbolText text={line.label} />
            </span>
            <span className="text-xs break-words text-muted-foreground">
              <SymbolText text={line.line} />
            </span>
          </div>
        ))}
      </div>
    </div>,
    containerOf(target),
  )
}
