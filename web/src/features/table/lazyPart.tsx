import { createElement, lazy, Suspense } from 'react'
import type { ComponentType } from 'react'

/** A part of the table whose code loads apart from it: `Part` draws it (nothing while it loads), `load` fetches it. */
export interface LazyPart<P extends object> {
  Part: ComponentType<P>
  load: () => Promise<unknown>
}

/**
 * The component `load` imports, loaded once by whichever asks first: a preload or the first draw. A part whose code
 * is in before its first draw draws in that pass, with no empty frame.
 */
export function lazyPart<P extends object>(load: () => Promise<ComponentType<P>>): LazyPart<P> {
  let loaded: { default: ComponentType<P> } | null = null
  let loading: Promise<{ default: ComponentType<P> }> | null = null
  const start = (): Promise<{ default: ComponentType<P> }> => {
    loading ??= load().then((component) => (loaded = { default: component }))
    return loading
  }
  // `lazy` reads a thenable that settles at once in the same pass, where a promise always waits a tick; it only calls
  // `then`, so the plain thenable stands in for the promise its type asks for.
  const Body = lazy<ComponentType<P>>(() => {
    const ready = loaded
    if (ready === null) return start()
    const settled: PromiseLike<typeof ready> = { then: (settle) => settle?.(ready) as never }
    return settled as Promise<typeof ready>
  })
  function Part(props: P) {
    return <Suspense fallback={null}>{createElement(Body, props)}</Suspense>
  }
  return { Part, load: start }
}
