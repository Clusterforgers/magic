/** The invite link of a delve: `/delves/join/<code>`. */

/** The path that joins the party of `code`. */
export const delveJoinPath = (code: string): string => `/delves/join/${encodeURIComponent(code)}`

/** The address a friend opens on `origin` (such as `https://play.example`). */
export const delveJoinUrl = (origin: string, code: string): string => `${origin}${delveJoinPath(code)}`

/** The code a player typed, or the one inside a link they pasted in its place. */
export function delveCodeOf(typed: string): string {
  const text = typed.trim()
  const linked = /\/delves\/join\/([^/?#\s]+)/.exec(text)?.[1]
  if (linked === undefined) return text
  try {
    return decodeURIComponent(linked)
  } catch {
    return linked
  }
}
