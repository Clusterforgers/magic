/** The code of the table's second chunk (`laterParts.ts`), loaded once; the tests take it at once (`vite.config.ts`). */
type Parts = typeof import('./laterParts')

let parts: Parts | null = null
let loading: Promise<Parts> | null = null

/** The parts, or null while their code is on its way. */
export const partsNow = (): Parts | null => parts

/** Loads the parts. */
export function loadParts(): Promise<Parts> {
  loading ??= import('./laterParts').then(
    (module) => (parts = module),
    (error: unknown) => {
      // A connection that was gone: the next one who asks tries again.
      loading = null
      throw error
    },
  )
  return loading
}
