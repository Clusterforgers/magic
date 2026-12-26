/**
 * The one tip shown while somebody writes feedback: fixed rules over the text, in the page alone. A tip stands only
 * where it is right far more often than wrong, so most texts get none; it never stops a sending and never judges.
 */
import type { FeedbackKind } from '@/protocol/generated'
import { charsOf } from './words'

/** Which tip it is. */
export type TipId = 'key' | 'email' | 'two' | 'which_card' | 'which' | 'before' | 'long'

/** A tip: what it is about and what it says. */
export interface Tip {
  id: TipId
  text: string
}

const TEXT: Record<TipId, string> = {
  key: 'This holds a private link or key. Take it out: the server refuses it.',
  email: 'You can leave your e-mail address out. The answer comes here, under Yours.',
  two: 'Two things? Send the second one by itself, so each gets its own answer.',
  which_card: 'Which card was it? Its name helps most.',
  which: 'Which card, button or page? One name helps most.',
  before: 'What did you do just before? That is how we find it.',
  long: 'One or two sentences are enough. What matters most?',
}

// A seat's address (`/game/…#…`), or a run of digits and letters only a machine writes.
const KEY = /\/(?:game|watch|join)\/\S*#\S+|\btoken=\S+|(?:[0-9a-f][\s-]?){32,}/iu
const EMAIL = /[^\s@]+@[^\s@]+\.[a-z]{2,}/iu
// Only words that open a second matter, at the start of a sentence or after a comma, or a numbered list.
const SECOND_MATTER =
  /,\s*(?:and\s+)?also\b|[.!?;\n]\s*(?:also|another thing|second(?:ly)?|and also|one more thing|besides|next thing|plus)\b|(?:^|\s)1[.)]\s.+\s2[.)]\s/iu
// A text about "the card" or "my creature" from its first words on. Further in, the card that matters is often named
// before it ("lightning bolt did 3 to my creature").
const UNNAMED_CARD =
  /^(?:(?:when|if|and|so|idk|something|weird|wrong|with|is|there|i|cast|played|play)\s+)*(?:a|the|my|one|this|that|some) (?:card|creature|spell|artifact|enchantment|planeswalker)\b(?!\s+(?:named|called|list|view|image|picture|search|preview|text|name|size|back|art|pool|type|menu|page))/iu
// Texts that say only that something fails.
const NOTHING_NAMED =
  /^(?:(?:it|this|that|the (?:game|site|page|app|thing)|something|everything|nothing|game|site|page)\s+)?(?:(?:is|was|does|did|do|has|just|totally|completely|still|always|not|n't|isn't|doesn't|didn't|dont|doesnt|didnt|is not|does not)\s+)*(?:work(?:s|ing|ed)?|broken?|bugs?|buggy|bugged|bad|crash(?:es|ed|ing)?|freez(?:es|ing)|froze(?:n)?|stuck|wrong|fail(?:s|ed)?|error|lag(?:s|gy)?)(?:\s+(?:sometimes|again|for me|at all|a lot|always|here|please|fix|pls))*[\s.!?]*$/iu
// "it wont let me cast it": something is refused, and nothing says what.
const REFUSED =
  /^(?:it|this|the game)\s+(?:wo|do|does|did|would)(?:\s*n['’]?o?t)\s+let\s+me(?:\s+\w+){0,2}[\s.!?]*$/iu
const TIME_OR_CAUSE =
  /\b(?:when|whenever|while|after|before|once|if|then|during|until|every time|each time|as soon as|clicked|clicking|pressed|pressing|tapped|tried|trying|opened|opening|because|by|since|on (?:my|the|turn)|in (?:my|the)|at (?:my|the)|from the)\b/iu
const STOPPED = /\b(?:crash|fr[eo]ez|froze|stuck|lag)/iu
// Words of trouble that need a story to be found again.
const HAPPENED =
  /\b(?:crash(?:ed|es)?|froze|frozen|freezes|stuck|disappear(?:ed|s)?|vanished|hang(?:s|ed)?|hung|kicked|disconnected|error|black screen|blank|gone|lost)\b/iu

/** Whether a word after the first is written as a name: a capital inside the text, a quote or a number. */
function namesSomething(text: string): boolean {
  if (/["“”'‘’«»][^"“”'‘’«»]{3,}["“”'‘’«»]/u.test(text)) return true
  const words = text.trim().split(/\s+/u)
  // In a text written in capitals throughout a capital names nothing.
  if (text === text.toUpperCase()) return false
  return words.some(
    (word, at) =>
      at > 0 &&
      /^\p{Lu}\p{Ll}{2,}/u.test(word) &&
      !/[.!?:]$/u.test(words[at - 1] ?? '') &&
      // The name of the game is no card's.
      !/^(?:Magic|Please|Thanks|English|German)/u.test(word),
  )
}

/** At most one tip for a text, the most useful first; `null` when nothing would clearly help. */
export function tipFor(kind: FeedbackKind, first: string, second: string): Tip | null {
  const both = `${first}\n${second}`
  const tip = (id: TipId): Tip => ({ id, text: TEXT[id] })
  if (KEY.test(both)) return tip('key')
  if (EMAIL.test(both)) return tip('email')
  if (SECOND_MATTER.test(first) || SECOND_MATTER.test(second)) return tip('two')
  const said = first.trim()
  if (charsOf(said) >= 5 && second.trim() === '') {
    if (REFUSED.test(said)) return tip('which')
    // A game that stops is found again by its story, anything else by its name.
    if (NOTHING_NAMED.test(said)) return tip(kind === 'wrong' && STOPPED.test(said) ? 'before' : 'which')
  }
  if (charsOf(said) >= 12) {
    if (kind === 'wrong' && UNNAMED_CARD.test(said) && !namesSomething(both)) return tip('which_card')
    if (kind === 'wrong' && HAPPENED.test(first) && !TIME_OR_CAUSE.test(both)) return tip('before')
  }
  if (charsOf(said) > 170 && charsOf(second.trim()) > 120) return tip('long')
  return null
}
