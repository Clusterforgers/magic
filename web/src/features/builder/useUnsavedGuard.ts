import { useBlocker } from '@tanstack/react-router'
import { useEffect } from 'react'
import { holdPage } from '@/lib/newPage'
import type { Resolver } from './LeaveDialog'

/**
 * Guards unsaved changes. A navigation inside the app is held by the router until the returned resolver says go on or
 * back (`LeaveDialog` asks), except the way to sign in, which a save needs and which comes back. The changes are kept in
 * the browser (`keptDraft.ts`), so a reload or a closed tab asks nothing; only where they could not be kept (`kept`
 * false) does the browser's own prompt stand. Nothing is guarded while `dirty` is false.
 */
export function useUnsavedGuard(dirty: boolean, kept: boolean): Resolver {
  const blocker = useBlocker({
    shouldBlockFn: ({ next }) => !(kept && next.pathname === '/login'),
    disabled: !dirty,
    // The router only listens for this on a browser history; the effect below does it for every history.
    enableBeforeUnload: false,
    withResolver: true,
  })
  useEffect(() => (dirty ? holdPage(() => true) : undefined), [dirty])
  useEffect(() => {
    if (!dirty || kept) return
    const ask = (event: BeforeUnloadEvent): void => {
      event.preventDefault()
      event.returnValue = ''
    }
    window.addEventListener('beforeunload', ask)
    return () => window.removeEventListener('beforeunload', ask)
  }, [dirty, kept])
  return blocker
}
