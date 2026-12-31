/** The targets a spell or an ability could take and that would end it, since they leave a later one nothing to take: marked, never pressed, and named with what is missing (CR 601.2c). */
import type { BarredTarget, ObjectId, Target } from '@/protocol/generated'
import type { CardNote, CardNotes } from './marks'

/** The most targets named with their reason; the others are counted. */
export const NAMED_MOST = 3

/** What is missing after a target, in a few words: "No target creature that player controls". */
export const wantsWords = (wants: string): string =>
  `No ${wants.replace(/^(up to \w+|any number of) /, '').replace(/^another /, 'other ')}`

/** "A", "A and B", "A, B and C", "A, B, C and 4 others". */
function listed(names: readonly string[]): string {
  const said = [...new Set(names)]
  const more = said.length - NAMED_MOST
  const parts = more > 0 ? [...said.slice(0, NAMED_MOST), `${more} ${more === 1 ? 'other' : 'others'}`] : said
  const last = parts.at(-1) ?? ''
  return parts.length < 2 ? last : `${parts.slice(0, -1).join(', ')} and ${last}`
}

/** One sentence for each thing that is missing: "Not now: Bear and Elf. No target creature that player controls."; empty without a barred target. */
export function barredTargetWords(
  barred: readonly BarredTarget[],
  nameOf: (target: Target) => string,
): string {
  return [...new Set(barred.map(({ wants }) => wants))]
    .map((wants) => {
      const names = barred.filter((one) => one.wants === wants).map(({ target }) => nameOf(target))
      return `Not now: ${listed(names)}. ${wantsWords(wants)}.`
    })
    .join(' ')
}

/** `notes` with the reason written on each barred card of the table: at its foot while it is pointed at, and in its preview. */
export function withBarredNotes(notes: CardNotes, barred: readonly BarredTarget[]): CardNotes {
  if (barred.length === 0) return notes
  const all = new Map<ObjectId, CardNote>(notes)
  for (const { target, wants } of barred) {
    if (!('Object' in target)) continue
    const words = wantsWords(wants)
    all.set(target.Object.id, {
      words: `Not a target now. ${words}`,
      hint: words,
      line: `${words}.`,
      blocked: {},
    })
  }
  return all
}
