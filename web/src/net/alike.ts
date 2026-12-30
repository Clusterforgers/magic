/**
 * Objects alike on the wire: an object that equals an earlier one of its list in all but its id is sent as
 * `{id: 102, like: 101}` (`mtg-protocol`, `alike.rs`), so a move that makes hundreds of tokens sends what they share once.
 */
import { isRecord } from './check'

/**
 * `list` with every object that is only said to be like an earlier one written out; the parts of those alike are the very
 * same references. One that names no earlier object stays as it is, for the reader's own check to refuse.
 */
export function wholeObjects(list: unknown): unknown {
  if (!Array.isArray(list) || !list.some((one) => isRecord(one) && one.like !== undefined)) return list
  const seen = new Map<unknown, Record<string, unknown>>()
  return list.map((one: unknown) => {
    if (!isRecord(one)) return one
    const first = one.like === undefined ? undefined : seen.get(one.like)
    const whole = first === undefined ? one : { ...first, id: one.id }
    seen.set(whole.id, whole)
    return whole
  })
}

/** `value` (a view, a batch) with its `objects` written out. */
export function withWholeObjects(value: unknown): unknown {
  return isRecord(value) && value.objects !== undefined
    ? { ...value, objects: wholeObjects(value.objects) }
    : value
}
