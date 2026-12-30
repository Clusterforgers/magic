/**
 * A message of the server as a bench reads it off the socket: objects alike, sent as `{id, like}`, are written out as the
 * page does (`src/net/alike.ts`).
 */

/** `objects` with every one that is like an earlier one written out. */
function whole(objects) {
  const seen = new Map()
  for (const one of objects)
    seen.set(one.id, one.like === undefined ? one : { ...seen.get(one.like), id: one.id })
  return [...seen.values()]
}

/** The message of a frame. */
export function readFrame(text) {
  const message = JSON.parse(String(text))
  if (message.type === 'Events') return { ...message, objects: whole(message.objects) }
  if (message.type !== 'Snapshot') return message
  return { ...message, state: { ...message.state, objects: whole(message.state.objects) } }
}
