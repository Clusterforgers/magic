import { use, useCallback, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { TableOptionsContext } from '@/features/table/tableOptions'

/**
 * A finished table with `bar` under it: the table gives up the bar's height (`TableOptions.foot`), so the bar covers no
 * seat, card or life total, however many lines its words take.
 */
export function LookBack({ bar, children }: { bar: ReactNode; children: ReactNode }) {
  const options = use(TableOptionsContext)
  const [foot, setFoot] = useState(0)
  const measure = useCallback((element: HTMLElement | null) => {
    if (element === null) return undefined
    const read = (): void => setFoot(Math.ceil(element.getBoundingClientRect().height))
    read()
    const watcher = typeof ResizeObserver === 'function' ? new ResizeObserver(read) : null
    watcher?.observe(element)
    return () => {
      watcher?.disconnect()
      setFoot(0)
    }
  }, [])
  const table = useMemo(() => ({ ...options, foot }), [options, foot])
  return (
    <>
      <TableOptionsContext value={table}>{children}</TableOptionsContext>
      {bar === null ? null : (
        <div
          ref={measure}
          data-slot="look-back"
          className="fixed inset-x-0 bottom-0 z-50 border-t bg-popover"
        >
          <div className="mx-auto max-w-page px-2 py-1">{bar}</div>
        </div>
      )}
    </>
  )
}
