import { createElement, lazy, memo, Suspense, useEffect, useState } from 'react'
import type { ComponentType } from 'react'
import { comeThrough } from '@/lib/newPage'

/** A part of the table whose code loads apart from it: `Part` draws it (nothing while it loads), `load` fetches it. */
export interface LazyPart<P extends object> {
  Part: ComponentType<P>
  load: () => Promise<unknown>
  /** Whether the code is in, so `Part` draws in the pass that asks for it. */
  ready: () => boolean
}

/**
 * The component `load` imports, loaded once by whichever asks first: a preload or the first draw. A part whose code
 * is in before its first draw draws in that pass, with no empty frame. A drawn part waits for its code through a lost
 * connection and a release (`comeThrough`); a preload just fails and is asked for again. `now` gives code that came with another part's.
 */
export function lazyPart<P extends object>(
  load: () => Promise<ComponentType<P>>,
  now: () => ComponentType<P> | null = () => null,
): LazyPart<P> {
  let loaded: ComponentType<P> | null = null
  let loading: Promise<{ default: ComponentType<P> }> | null = null
  const start = (): Promise<{ default: ComponentType<P> }> => {
    loading ??= load().then(
      (component) => ({ default: (loaded = component) }),
      (error: unknown) => {
        // A preload while the connection was gone: the next one who asks tries again.
        loading = null
        throw error
      },
    )
    return loading
  }
  const current = (): ComponentType<P> | null => (loaded ??= now())
  const Body = lazy(() => comeThrough(start))
  function Part(props: P) {
    // Settled at the first draw, so code that comes in later does not start the part afresh.
    const [ready] = useState(() => ({ body: current() }))
    if (ready.body !== null) return createElement(ready.body, props)
    return <Suspense fallback={null}>{createElement(Body as ComponentType<P>, props)}</Suspense>
  }
  // Memoised, so the table drawing itself again does not draw a part whose props are the same.
  return { Part: memo(Part) as unknown as ComponentType<P>, load: start, ready: () => current() !== null }
}

/**
 * Whether the code of `part` is in, for a page that shows something else until then; it asks for the code and draws
 * again once it came. A load that fails counts as in, so drawing the part throws it to the page's error screen.
 */
export function useReady(part: Pick<LazyPart<object>, 'load' | 'ready'> | null): boolean {
  const [settled, settle] = useState<LoadedOf>(null)
  useEffect(() => {
    if (part === null || part.ready()) return
    let mounted = true
    const redraw = (): void => {
      if (mounted) settle(part)
    }
    comeThrough(part.load).then(redraw, redraw)
    return () => {
      mounted = false
    }
  }, [part])
  return part === null || part.ready() || settled === part
}

/** The part whose load ended last, or none yet. */
type LoadedOf = Pick<LazyPart<object>, 'load' | 'ready'> | null
