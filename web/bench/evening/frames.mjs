/** The frames of a recorded game as another page hears them (`again.mjs`). */

/** What a preview asks: the decision, whose number is the same in the played game, and the answer it tries. */
export const previewOf = ({ decision, answer }) => JSON.stringify([decision, answer])

/**
 * What the page hears: the server's frames, and at each answer of the recorded player the question again with its clock
 * run out, which takes it off the page as the answer did.
 */
export function script(frames) {
  const heard = []
  const forecasts = new Map()
  const asked = new Map()
  let question = null
  for (const { t, way, text } of frames) {
    const message = JSON.parse(text)
    if (way === 'out') {
      if (message.type === 'Preview')
        asked.set(message.decision, [...(asked.get(message.decision) ?? []), previewOf(message)])
      if (message.type.startsWith('Answer') && question !== null)
        heard.push({ t, text: JSON.stringify({ ...question, deadline_ms: 1 }) })
      continue
    }
    if (message.type === 'Forecast') {
      // The server answers the previews of a decision in the order they came.
      const preview = asked.get(message.decision)?.shift()
      if (preview !== undefined) forecasts.set(preview, text)
      continue
    }
    if (message.type === 'Decision') question = message
    heard.push({ t, text })
  }
  return { heard, forecasts }
}
