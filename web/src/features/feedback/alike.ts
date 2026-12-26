/** Which planned titles look like what somebody is writing, by the words they share. */
import type { PlannedFeedback } from '@/protocol/generated'

// Words that are in every second sentence and say nothing about what it is about.
const COMMON = new Set(
  'about after again all also always and any are ask back bad been before best better bit but button can cannot cant card cards click could did does dont each else even ever every find fix for from game games get gets give good had hard has have her here him his how into its just know let like little make makes many may maybe me more most much must need never new nice not now off often one only other our out over own page people play played player players please press put really same say see set she should show shows some something still such take than that the their them then there these they thing things think this those time too try turn under use used very want wants was way were what when where which while who why will with work works would wrong yes yet you your'.split(
    ' ',
  ),
)

/** A word without its common endings, so "sorting decks" meets "sort a deck". */
function stem(word: string): string {
  for (const end of ['ings', 'ing', 'ies', 'ed', 'es', 's']) {
    if (word.endsWith(end) && word.length - end.length >= 3) {
      const base = word.slice(0, -end.length)
      return end === 'ies' ? `${base}y` : base.replace(/(.)\1$/u, '$1')
    }
  }
  return word.replace(/(.)\1$/u, '$1').replace(/e$/u, '')
}

/** The words of a text that say what it is about. */
export function wordsOf(text: string): Set<string> {
  const words =
    text
      .normalize('NFKC')
      .toLowerCase()
      .replaceAll(/['’]/gu, '')
      .match(/[\p{L}\p{N}]+/gu) ?? []
  return new Set(words.filter((word) => word.length >= 3 && !COMMON.has(word)).map(stem))
}

/**
 * The planned titles that share enough with `text`, the closest first: two words, or the only word that says what the
 * title is about. A word that many titles hold weighs less than a rare one.
 */
export function alike(text: string, planned: readonly PlannedFeedback[], most = 3): PlannedFeedback[] {
  const said = wordsOf(text)
  if (said.size === 0) return []
  const titles = planned.map((plan) => ({ plan, words: wordsOf(plan.title) }))
  const held = new Map<string, number>()
  for (const { words } of titles) for (const word of words) held.set(word, (held.get(word) ?? 0) + 1)
  return titles
    .map(({ plan, words }) => {
      const shared = [...words].filter((word) => said.has(word))
      const enough = shared.length >= 2 || (shared.length === 1 && words.size === 1)
      const score = enough ? shared.reduce((sum, word) => sum + 1 / (held.get(word) ?? 1), 0) : 0
      return { plan, score: score + (enough ? shared.length / words.size : 0) }
    })
    .filter(({ score }) => score > 0)
    .sort((a, b) => b.score - a.score)
    .slice(0, most)
    .map(({ plan }) => plan)
}
