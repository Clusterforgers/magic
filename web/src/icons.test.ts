/** Goal: the build imports each icon from its own file, whatever name or shape the import has, and leaves every other import and the line count alone. */
import { describe, expect, it } from 'vitest'
import { importIcons } from '../vite.icons'

const FILES = new Map([
  ['X', 'icons/x.mjs'],
  ['XIcon', 'icons/x.mjs'],
  ['Hand', 'icons/hand.mjs'],
])
const from = (name: string, file: string) => `import ${name} from 'lucide-react/dist/esm/icons/${file}.mjs'`

describe('icons in the build', () => {
  it.each([
    ['one icon', `import { X } from 'lucide-react'`, from('X', 'x')],
    ['two', `import { X, Hand } from "lucide-react";`, `${from('X', 'x')};${from('Hand', 'hand')}`],
    ['another name of it', `import { XIcon } from 'lucide-react'`, from('XIcon', 'x')],
    ['a name given here', `import { Hand as Palm } from 'lucide-react'`, from('Palm', 'hand')],
    ['a list over lines', `import {\n  X,\n} from 'lucide-react'\nlet a`, `${from('X', 'x')}\n\n\nlet a`],
    [
      'what is no icon',
      `import { X, createIcon } from 'lucide-react'`,
      `${from('X', 'x')};import { createIcon } from 'lucide-react'`,
    ],
    [
      'a type alone',
      `import type { LucideIcon } from 'lucide-react'`,
      `import type { LucideIcon } from 'lucide-react'`,
    ],
    ['another package', `import { X } from 'other'`, `import { X } from 'other'`],
  ])('%s', (_what, code, want) => {
    expect(importIcons(code, FILES)).toBe(want)
  })
})
