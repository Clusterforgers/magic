/** Stands in for `features/table/laterCode.ts` in the tests: a table there is whole in its first draw. */
import * as parts from '@/features/table/laterParts'

/** The parts, there from the start. */
export const partsNow = (): typeof parts => parts

/** The parts again, as a loaded module gives them. */
export const loadParts = (): Promise<typeof parts> => Promise.resolve(parts)
