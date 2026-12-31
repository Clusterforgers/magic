import type { Skip } from '@/lib/glossary'
import { KEYWORDS } from './later'
import { useReady } from './lazyPart'

/** `KeywordText` once the glossary is in; until then the text alone, in the same place. */
export function KeywordText({ text, skip }: { text: string; skip?: Skip | undefined }) {
  return useReady(KEYWORDS) ? <KEYWORDS.Part text={text} skip={skip} /> : <span>{text}</span>
}
