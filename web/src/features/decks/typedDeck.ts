/** What was typed into the deck dialogs and not saved yet, kept in this tab so a closed dialog or a reload loses nothing. */
import { isRecord, isText } from '@/net/check'

/** The dialog the words were typed in. */
export type DeckDialog = 'new' | 'import'

/** The words of a dialog. */
export interface TypedDeck {
  name: string
  format: string
  /** The list of an import. */
  text: string
}

const keyOf = (dialog: DeckDialog): string => `magic.typedDeck.${dialog}`

/** What was typed into `dialog` before, or null. */
export function readTyped(dialog: DeckDialog): TypedDeck | null {
  try {
    const kept: unknown = JSON.parse(window.sessionStorage.getItem(keyOf(dialog)) ?? 'null')
    if (!isRecord(kept) || !isText(kept.name) || !isText(kept.format) || !isText(kept.text)) return null
    return { name: kept.name, format: kept.format, text: kept.text }
  } catch {
    return null
  }
}

/** Keeps what is typed into `dialog`; a name and a list that are both empty are forgotten. */
export function keepTyped(dialog: DeckDialog, typed: TypedDeck): void {
  if (typed.name === '' && typed.text === '') return dropTyped(dialog)
  try {
    window.sessionStorage.setItem(keyOf(dialog), JSON.stringify(typed))
  } catch {
    // A browser that keeps nothing still saves the deck.
  }
}

/** Forgets what was typed into `dialog`: the deck is saved. */
export function dropTyped(dialog: DeckDialog): void {
  try {
    window.sessionStorage.removeItem(keyOf(dialog))
  } catch {
    // Nothing was kept.
  }
}
