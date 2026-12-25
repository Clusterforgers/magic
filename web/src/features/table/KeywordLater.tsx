import { KEYWORDS } from './later'
import { useReady } from './lazyPart'

/** `KeywordText` once the glossary is in; until then the text alone, in the same place. */
export function KeywordText({ text }: { text: string }) {
  return useReady(KEYWORDS) ? <KEYWORDS.Part text={text} /> : <span>{text}</span>
}
