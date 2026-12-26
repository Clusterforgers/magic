/** The forms of a line for less and less room, each in whole words, and the hook that finds the one that fits. */
import { useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'

/** A word a cut line does not end on: it promises one that is gone. */
const LEADS_ON = /^(a|an|and|at|by|for|from|in|into|of|on|or|the|to|with|\+|·|—)$/iu

/** `text`, then the forms of `short` when it has some, then `text` with ever fewer words and an ellipsis, down to its first word. */
export function shorterForms(text: string, short?: readonly string[]): readonly string[] {
  if (short !== undefined) return [text, ...short]
  const words = text.split(' ')
  const forms = [text]
  for (let end = words.length - 1; end > 0; end -= 1)
    if (!LEADS_ON.test(words[end - 1] ?? ''))
      forms.push(
        `${words
          .slice(0, end)
          .join(' ')
          .replace(/[,.;:]$/u, '')}…`,
      )
  return forms
}

/** The first of `forms` that `ref` draws without cutting it; the last when none does. `forms` must keep its identity. */
export function useWholeWords(ref: RefObject<HTMLElement | null>, forms: readonly string[]): string {
  const [tried, setTried] = useState({ forms, at: 0 })
  const at = tried.forms === forms ? tried.at : 0
  useLayoutEffect(() => {
    const box = ref.current
    if (box !== null && box.scrollWidth > box.clientWidth && at < forms.length - 1)
      setTried({ forms, at: at + 1 })
  }, [ref, forms, at])
  return forms[at] ?? ''
}
