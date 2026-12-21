/**
 * The search parser of a dev page in a production build, where the page is not found and its search is never read:
 * `validateSearch: import.meta.env.DEV ? parse : unreadSearch` keeps the parser, and the fixtures it reads, out of the
 * entry chunk.
 */
export function unreadSearch(search: Record<string, unknown>): never {
  return search as never
}
