import { useId } from 'react'
import type { ComponentProps, KeyboardEvent, ReactNode } from 'react'
import { TAB, TAB_LIST } from '@/components/ui/tabs'
import { cn } from '@/lib/utils'
import type { SideTab } from './sideCounts'

/** Where a key moves among `count` tabs from `at`, round the ends; null for a key that does not move. */
function tabAt(key: string, at: number, count: number, upright: boolean): number | null {
  if (key === (upright ? 'ArrowDown' : 'ArrowRight')) return (at + 1) % count
  if (key === (upright ? 'ArrowUp' : 'ArrowLeft')) return (at - 1 + count) % count
  if (key === 'Home') return 0
  return key === 'End' ? count - 1 : null
}

/** One tab as the side area describes it: the props of its button. */
export interface SideTabItem extends Omit<ComponentProps<'button'>, 'value'> {
  tab: SideTab
}

/**
 * The side area's tabs and the panel of the one on show (ARIA tabs, chosen by a press or Enter, not by the arrows).
 * They keep no state of their own, so a question that brings a tab forward draws them once.
 */
export function SideTabBar({
  tab: shown,
  tabs,
  upright = false,
  listClassName,
  after,
  panel,
}: {
  tab: SideTab
  tabs: readonly SideTabItem[]
  /** The tabs stand under each other. */
  upright?: boolean
  listClassName?: string
  /** What stands behind the tabs. */
  after?: ReactNode
  /** Draws the panel where the caller has room for it, given the props that tie it to its tab. */
  panel: (tie: ComponentProps<'div'>) => ReactNode
}) {
  const id = useId()
  const move = (event: KeyboardEvent<HTMLElement>): void => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const all = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]')]
    const at = all.findIndex((one) => one === document.activeElement)
    const to = at < 0 ? null : tabAt(event.key, at, all.length, upright)
    if (to === null) return
    event.preventDefault()
    all[to]?.focus()
  }
  return (
    <div data-slot="tabs" className="flex min-h-0 flex-1 flex-col">
      <div
        role="tablist"
        aria-orientation={upright ? 'vertical' : undefined}
        data-slot="tabs-list"
        className={cn(TAB_LIST, listClassName)}
        onKeyDown={move}
      >
        {tabs.map(({ tab, className, ...props }) => (
          <button
            key={tab}
            type="button"
            role="tab"
            id={`${id}-${tab}`}
            aria-selected={tab === shown}
            aria-controls={tab === shown ? `${id}-panel` : undefined}
            tabIndex={tab === shown ? 0 : -1}
            data-slot="tabs-trigger"
            data-active={tab === shown ? '' : undefined}
            className={cn(TAB, className)}
            {...props}
          />
        ))}
      </div>
      {after}
      {panel({ id: `${id}-panel`, role: 'tabpanel', tabIndex: 0, 'aria-labelledby': `${id}-${shown}` })}
    </div>
  )
}
