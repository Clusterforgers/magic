import { anchor } from '@/features/learn/anchors'
import {
  ChevronsRightIcon,
  HandIcon,
  LayersIcon,
  MessageSquareIcon,
  PanelRightIcon,
  PanelRightOpenIcon,
  ScrollTextIcon,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import type { CSSProperties, KeyboardEvent } from 'react'
import { useEffect } from 'react'
import { createPortal } from 'react-dom'
import { Button } from '@/components/ui/button'
import { whenIdle } from '@/features/cards/prefetch'
import { usePlay } from '@/features/game/gameContext'
import { Sheet, SheetContent, SheetTitle } from '@/components/ui/sheet'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { cn } from '@/lib/utils'
import { SIDE_DECISION_MIN_PX } from './layout'
import { ChatPanel } from './ChatPanel'
import { LogPanel } from './LogPanel'
import { lazyPart } from './lazyPart'
import { useSide } from './sideContext'
import { setSideFolded } from './sideFold'
import { countLabel } from './sideCounts'
import type { SideTab } from './sideCounts'
import { StackPanel } from './StackPanel'

// The tab is opened by a press: its code loads apart from the table, once the table is idle.
const COMMANDS = lazyPart(() => import('./manual/panel/CommandsPanel').then((module) => module.CommandsPanel))

/** Loads the code of the Commands tab, so the panel draws at once when it is opened. */
export const preloadCommands = (): Promise<unknown> => COMMANDS.load()

const TABS: ReadonlyArray<{ tab: SideTab; label: string; Icon: LucideIcon }> = [
  { tab: 'commands', label: 'Commands', Icon: HandIcon },
  { tab: 'log', label: 'Log', Icon: ScrollTextIcon },
  { tab: 'chat', label: 'Chat', Icon: MessageSquareIcon },
  { tab: 'stack', label: 'Stack', Icon: LayersIcon },
]

/** The coach's anchor of a side tab: Log and Commands carry one. */
function tabAnchor(tab: SideTab) {
  if (tab === 'log') return anchor('side.tab.log')
  if (tab === 'stack') return anchor('side.tab.stack')
  return tab === 'commands' ? anchor('side.tab.commands') : {}
}

/** The side area's name for a seat, which has Commands, and for a viewer that is no seat. */
export const SEATED_NAME = 'Commands, log, chat and stack'
const SPECTATOR_NAME = 'Log, chat and stack'

/** What a count means to a screen reader. */
const COUNT_WORDS: Record<SideTab, string> = {
  commands: '',
  log: 'unread',
  chat: 'unread',
  stack: 'on the stack',
}

/**
 * The count on a tab, drawn only when it is above zero: unread lines, or spells on the stack. Where the tab is named
 * by an `aria-label` that already has the count, the badge is `hidden` from assistive technology.
 */
function Count({ tab, className, hidden = false }: { tab: SideTab; className?: string; hidden?: boolean }) {
  const count = useSide().counts[tab]
  if (count === 0) return null
  return (
    <span
      data-slot="side-count"
      data-tab={tab}
      aria-hidden={hidden || undefined}
      className={cn(
        'inline-flex h-4 min-w-4 items-center justify-center rounded-full px-1 text-xs font-medium tabular-nums',
        tab === 'stack' ? 'bg-foreground text-background' : 'bg-primary text-on-primary',
        className,
      )}
    >
      {countLabel(count)}
      {/* The space is outside the span: a name is built from trimmed pieces, which would run "3" into "unread". */}
      {hidden ? null : ' '}
      {hidden ? null : <span className="sr-only">{COUNT_WORDS[tab]}</span>}
    </span>
  )
}

/** The tabs of the viewer: a seat has Commands first, a viewer that is no seat has none. */
function useTabs(): typeof TABS {
  const seated = usePlay((state) => state.seat !== null)
  return seated ? TABS : TABS.filter(({ tab }) => tab !== 'commands')
}

/** The side area's name for this viewer: what its tabs hold. */
function useSideName(): string {
  return usePlay((state) => state.seat !== null) ? SEATED_NAME : SPECTATOR_NAME
}

/** The panels; only the one on show is in the page. */
function Panels() {
  return (
    <>
      <TabsContent value="commands" className="h-full">
        <COMMANDS.Part />
      </TabsContent>
      <TabsContent value="log" className="h-full">
        <LogPanel />
      </TabsContent>
      <TabsContent value="chat" className="h-full">
        <ChatPanel />
      </TabsContent>
      <TabsContent value="stack" className="h-full overflow-y-auto">
        <StackPanel />
      </TabsContent>
    </>
  )
}

// A press on the tab bar goes through `activate`, so Base UI's own change of value is left out.
const noChange = (): void => undefined

/** Log, Chat and Stack as tabs with their counts, and the panel of the one on show. */
function TabbedPanels({ listClassName }: { listClassName?: string }) {
  const side = useSide()
  const tabs = useTabs()
  useEffect(() => whenIdle(() => void preloadCommands()), [])
  return (
    <Tabs value={side.tab} onValueChange={noChange} className="min-h-0 flex-1 gap-0">
      <TabsList className={cn('m-2 w-auto', listClassName)}>
        {tabs.map(({ tab, label }) => (
          <TabsTrigger
            key={tab}
            value={tab}
            {...tabAnchor(tab)}
            className="min-w-0 flex-auto gap-1 px-1"
            onClick={() => side.activate(tab)}
          >
            {label}
            {/* Explicit space: a screen reader joins the pieces of a name, and an inline span adds none. */}{' '}
            <Count tab={tab} />
          </TabsTrigger>
        ))}
      </TabsList>
      <div className="min-h-0 flex-1 px-2 pb-2">
        <Panels />
      </div>
    </Tabs>
  )
}

/**
 * The rail of a medium window: an icon tab each on the table's edge, opening the panel over the table's boards (the
 * overlay of `SidePanelMount`), which leaves the hand and the controls dock free.
 */
function Rail() {
  const side = useSide()
  const tabs = useTabs()
  const name = useSideName()
  const close = (event: KeyboardEvent): void => {
    if (event.key === 'Escape' && side.open) side.setOpen(false)
  }
  return (
    <aside
      aria-label={name}
      data-side="rail"
      data-open={side.open || undefined}
      onKeyDown={close}
      className="relative flex min-h-0 flex-col items-center border-l bg-surface py-1"
    >
      <Tabs value={side.tab} onValueChange={noChange} orientation="vertical" className="min-h-0 flex-1 gap-0">
        <TabsList className="flex-col bg-transparent p-0">
          {tabs.map(({ tab, label, Icon }) => {
            const count = side.counts[tab]
            return (
              <TabsTrigger
                key={tab}
                value={tab}
                {...tabAnchor(tab)}
                aria-label={count === 0 ? label : `${label}, ${countLabel(count)} ${COUNT_WORDS[tab]}`}
                title={label}
                className="relative size-11"
                onClick={() => side.activate(tab)}
              >
                <Icon aria-hidden="true" className="size-5" />
                <Count tab={tab} hidden className="absolute top-0.5 right-0.5 h-4 min-w-4 text-xs" />
              </TabsTrigger>
            )
          })}
        </TabsList>
        {side.foldable ? (
          // The viewer folded the column here: this opens it again, and the choice is kept for the next game.
          <Button
            variant="ghost"
            size="icon"
            data-slot="side-unfold"
            aria-label="Open the side panel"
            title="Open the side panel"
            className="mt-auto size-11"
            onClick={() => {
              side.setOpen(false)
              setSideFolded(false)
            }}
          >
            <PanelRightOpenIcon aria-hidden="true" className="size-5" />
          </Button>
        ) : null}
        {side.open && side.mount !== null
          ? createPortal(
              <div
                data-slot="rail-panel"
                className="pointer-events-auto absolute inset-y-0 right-0 w-80 border-l bg-surface p-2 shadow-e2"
              >
                <Panels />
              </div>,
              side.mount,
            )
          : null}
      </Tabs>
    </aside>
  )
}

/** The side column of a wide window: tabs on top, the panel under them, always up. */
function Column() {
  const name = useSideName()
  return (
    <aside
      aria-label={name}
      data-side="column"
      className="relative flex min-h-0 flex-col border-l bg-surface"
    >
      {/* On the column's edge, so the tabs keep their row: folds the column to its rail and gives the boards its width. */}
      <Button
        variant="outline"
        size="icon"
        data-slot="side-fold"
        aria-label="Fold the side panel"
        title="Fold the side panel"
        className="absolute top-14 -left-3 z-10 size-6 rounded-full bg-surface pointer-coarse:size-11"
        onClick={() => setSideFolded(true)}
      >
        <ChevronsRightIcon aria-hidden="true" className="size-4" />
      </Button>
      <TabbedPanels />
    </aside>
  )
}

/** The side area as the grid draws it: a column or a rail; a sheet is drawn from the top bar instead (`SideSheet`). */
export function SideTabs() {
  const { kind } = useSide()
  if (kind === 'column') return <Column />
  return kind === 'rail' ? <Rail /> : null
}

/** The button of the top bar that opens the sheet, with what wants a look on it. */
export function SideSheetButton({ compact = false }: { compact?: boolean }) {
  const side = useSide()
  const name = useSideName()
  if (side.kind !== 'sheet') return null
  const waiting = side.attention
  return (
    <Button
      variant="ghost"
      size={compact ? 'icon-sm' : 'icon'}
      className="relative"
      aria-haspopup="dialog"
      aria-expanded={side.open}
      {...anchor('side.open')}
      aria-label={waiting === 0 ? name : `${name}, ${countLabel(waiting)} new`}
      onClick={() => side.setOpen(!side.open)}
    >
      <PanelRightIcon aria-hidden="true" />
      {waiting === 0 ? null : (
        <span
          aria-hidden="true"
          data-slot="side-count"
          // The bar of a phone on its side is lower than the button.
          className="absolute top-0.5 right-0.5 inline-flex [@media(height<30rem)]:top-1.5 h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-xs font-medium text-on-primary tabular-nums"
        >
          {countLabel(waiting)}
        </span>
      )}
    </Button>
  )
}

/**
 * The overlay of the table's main area that an open rail panel or sheet is drawn into: the rows from the opponents down
 * to `rows` (`sidePanelRows`), so the top bar, the hand and the controls dock are never under it, and while `lowered` (a
 * prompt waits in the strip) no further than the top of the prompt sheet. It lets every press through but the panel's
 * own. A column needs none.
 */
export function SidePanelMount({ rows, lowered = false }: { rows: string; lowered?: boolean }) {
  const side = useSide()
  if (side.kind === 'column') return null
  // Lowered: the overlay ends where the prompt sheet of the strip starts, and keeps room for the tabs.
  const style: CSSProperties = lowered
    ? {
        gridRow: rows,
        gridColumn: '1 / -1',
        minHeight: SIDE_DECISION_MIN_PX,
      }
    : { gridRow: rows, gridColumn: '1 / -1' }
  return (
    <div
      ref={(element) => side.setMount(element)}
      data-slot="side-overlay"
      data-lowered={lowered || undefined}
      style={style}
      className="pointer-events-none relative z-40 min-h-0 min-w-0"
    />
  )
}

/** The sheet of a narrow window: it hangs from the top bar over the opponents' area and holds the same tabs. */
export function SideSheet() {
  const side = useSide()
  const name = useSideName()
  if (side.kind !== 'sheet' || side.mount === null) return null
  return (
    <Sheet open={side.open} onOpenChange={side.setOpen}>
      <SheetContent container={side.mount} data-side="sheet">
        <SheetTitle>{name}</SheetTitle>
        {/* The close button sits at the right end of the tab bar. */}
        <TabbedPanels listClassName="mr-12" />
      </SheetContent>
    </Sheet>
  )
}
