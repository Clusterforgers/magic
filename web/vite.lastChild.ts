import type { Plugin } from 'vite'

/** What Tailwind writes for `divide-*` and `space-*`: every child of a list but the last. */
const NOT_LAST = /:where\(([^\s()>]+)\s*>\s*:not\(:last-child\)\)/g

/**
 * The same selector asked list first. A browser that meets `:not(:last-child)` before the list notes every parent of the
 * page as depending on its last child, and styles a parent's whole content again whenever a child comes or goes.
 */
export function listFirst(css: string): string {
  return css.replace(NOT_LAST, ':where(:is($1 > *):not(:last-child))')
}

/** Rewrites the utilities' selectors with `listFirst`; stands behind Tailwind's plugin. */
export function lastChild(): Plugin {
  return {
    name: 'last-child',
    enforce: 'pre',
    transform: {
      filter: { id: /\.css(?:$|\?)/ },
      handler: (code) => (code.includes(':last-child') ? { code: listFirst(code), map: null } : null),
    },
  }
}
