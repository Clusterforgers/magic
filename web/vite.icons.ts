import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import type { Plugin } from 'vite'

const PACKAGE = 'lucide-react'
const IMPORT = /import \{([^}]*)\} from ['"]lucide-react['"];?/g

/** The file of each icon by every name the package exports it under. */
function iconFiles(): Map<string, string> {
  const entry = createRequire(import.meta.url).resolve(`${PACKAGE}/package.json`)
  const list = readFileSync(entry.replace('package.json', `dist/esm/${PACKAGE}.mjs`), 'utf8')
  const files = new Map<string, string>()
  for (const [, names = '', file = ''] of list.matchAll(/export \{([^}]*)\} from '\.\/(icons\/[^']+)'/g))
    for (const [, name = ''] of names.matchAll(/default as (\w+)/g)) files.set(name, file)
  return files
}

/** `code` with each icon imported from its own file; a name that is no icon (a type) stays with the package. */
export function importIcons(code: string, files: ReadonlyMap<string, string>): string {
  return code.replace(IMPORT, (whole, list: string) => {
    const rest: string[] = []
    const lines: string[] = []
    for (const part of list.split(',').map((one) => one.trim())) {
      if (part === '') continue
      const [name = '', as = name] = part.split(/\s+as\s+/)
      const file = files.get(name)
      if (file === undefined) rest.push(part)
      else lines.push(`import ${as} from '${PACKAGE}/dist/esm/${file}'`)
    }
    if (lines.length === 0) return whole
    if (rest.length > 0) lines.push(`import { ${rest.join(', ')} } from '${PACKAGE}'`)
    // On one line and as many as before, so the lines of the source stay where a stack trace says they are.
    return lines.join(';') + '\n'.repeat(whole.split('\n').length - 1)
  })
}

/**
 * Imports each icon from its own file in the build. Through the package's list every page imports every icon, so all
 * that any page draws would load with the first.
 */
export function ownIcons(): Plugin {
  let files: Map<string, string> | null = null
  return {
    name: 'own-icons',
    apply: 'build',
    enforce: 'pre',
    transform(code, id) {
      if (!code.includes(PACKAGE) || id.includes('node_modules')) return null
      return { code: importIcons(code, (files ??= iconFiles())), map: null }
    },
  }
}
