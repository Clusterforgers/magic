/** What a Saga, a Class or a Case does next, in one sentence of its printed text (pure). */
import type { ObjectView } from '@/protocol/generated'

const ROMAN: Readonly<Record<string, number>> = { I: 1, II: 2, III: 3, IV: 4, V: 5, VI: 6, VII: 7 }

/** The line that opens a level: "{1}{G}: Level 2". */
const LEVEL = /: Level \d+$/

const plain = (line: string): string => line.replace(/\s*\([^()]*\)/g, '').trim()

function saga(object: ObjectView, lines: readonly string[]): string | null {
  const lore = (object.counters ?? []).find(([kind]) => typeof kind !== 'string' && kind.Other === 'lore')
  const done = lore?.[1] ?? 0
  for (const line of lines) {
    const [, numbers = '', text = ''] = /^([IV]+(?:, [IV]+)*) — (.+)$/.exec(line) ?? []
    const next = numbers.split(', ').find((number) => ROMAN[number] === done + 1)
    if (next !== undefined) return `Next is chapter ${next}: ${text}`
  }
  return done > 0 ? 'Its last chapter has come.' : null
}

function classLevel(object: ObjectView, lines: readonly string[]): string | null {
  const level = object.permanent?.level
  if (level === undefined) return null
  const at = lines.findIndex((line) => line.endsWith(`: Level ${level + 1}`))
  if (at === -1) return `Level ${level}, its last.`
  const cost = (lines[at] ?? '').split(':')[0] ?? ''
  const rest = lines.slice(at + 1)
  const end = rest.findIndex((line) => LEVEL.test(line))
  return `Level ${level}. Level ${level + 1} for ${cost}: ${(end === -1 ? rest : rest.slice(0, end)).join(' ')}`
}

function caseSolved(object: ObjectView, lines: readonly string[]): string | null {
  if (object.permanent?.solved === true) return 'Solved.'
  const line = lines.find((one) => one.startsWith('To solve — '))
  return line === undefined ? null : `Not solved yet: ${line.slice('To solve — '.length)}`
}

/** That sentence for a permanent whose printed text is `printed`; null for any other card. */
export function nextStep(object: ObjectView, printed: string | null): string | null {
  if (object.zone !== 'Battlefield' || printed === null) return null
  const lines = printed.split('\n').map(plain)
  if (object.subtypes.includes('Saga')) return saga(object, lines)
  if (object.subtypes.includes('Class')) return classLevel(object, lines)
  return object.subtypes.includes('Case') ? caseSolved(object, lines) : null
}
