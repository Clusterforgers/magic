/** Fails a test whose components set state in a loop, which in production blanks the page with React error #185. */

/**
 * What React logs for a render loop: the error itself (its words in development, its number in production), the
 * development warning for an effect that sets state on every render, and the warning for a store selector that never
 * returns the same value twice, which loops the same way.
 */
export const RENDER_LOOP =
  /Maximum update depth exceeded|Minified React error #185|getSnapshot should be cached/

/** Whether a `console.error` call with `args` reports a render loop. */
export function isRenderLoop(args: readonly unknown[]): boolean {
  return args.some((arg) => RENDER_LOOP.test(arg instanceof Error ? arg.message : String(arg)))
}

/** A wrapped `console.error` that keeps the render loops it hears. */
export interface RenderLoopGuard {
  /** The render loops heard since the last call. */
  take(): string[]
  /** Puts the unwrapped `console.error` back. */
  restore(): void
}

/**
 * Wraps `console.error` so render loops are kept. A loop is passed on to the console below unless `keep` is set, so a
 * test that makes loops on purpose takes them out of the setup's own guard.
 */
export function guardRenderLoops({ keep = false } = {}): RenderLoopGuard {
  let seen: string[] = []
  const original = console.error
  console.error = (...args: unknown[]) => {
    if (!isRenderLoop(args)) return original(...args)
    seen.push(args.map(String).join(' ').slice(0, 2000))
    if (!keep) original(...args)
  }
  return {
    take() {
      const found = seen
      seen = []
      return found
    },
    restore() {
      console.error = original
    },
  }
}
