/**
 * The viewer's "Text size" for what is read at the table: the card preview, the side panel and the log. Kept in this
 * browser's `localStorage`; the root element carries it (`data-text-size`) and `index.css` grows the type inside `.reads`.
 */
import { useSyncExternalStore } from 'react'

/** A step of the choice. */
export type TextSize = 'normal' | 'large' | 'largest'

/** The `localStorage` key of the choice; none while it is normal. */
export const TEXT_SIZE_KEY = 'mtg.textSize'

/** The steps in the order of the menu, with how many times the usual size each is (`--reads` in `index.css`). */
export const TEXT_SIZES: ReadonlyArray<{ value: TextSize; label: string; factor: number }> = [
  { value: 'normal', label: 'Normal', factor: 1 },
  { value: 'large', label: 'Large', factor: 1.2 },
  { value: 'largest', label: 'Largest', factor: 1.4 },
]

const listeners = new Set<() => void>()
// The choice of this page where storage is blocked, so the menu still answers.
let fallback: TextSize = 'normal'

const known = (value: string | null): TextSize =>
  TEXT_SIZES.find((size) => size.value === value)?.value ?? 'normal'

/** The kept choice, read now. */
export function textSize(): TextSize {
  try {
    return known(localStorage.getItem(TEXT_SIZE_KEY))
  } catch {
    return fallback
  }
}

/** Puts the choice on the page. */
function show(): void {
  const size = textSize()
  if (size === 'normal') delete document.documentElement.dataset.textSize
  else document.documentElement.dataset.textSize = size
}

/** Keeps `size` for every game in this browser and shows it at once. */
export function setTextSize(size: TextSize): void {
  fallback = size
  try {
    if (size === 'normal') localStorage.removeItem(TEXT_SIZE_KEY)
    else localStorage.setItem(TEXT_SIZE_KEY, size)
  } catch {
    // Blocked storage: the choice lasts for this page only.
  }
  changed()
}

function changed(): void {
  show()
  for (const listener of listeners) listener()
}

function subscribe(onChange: () => void): () => void {
  listeners.add(onChange)
  return () => {
    listeners.delete(onChange)
  }
}

/** The viewer's choice, followed across tabs. */
export function useTextSize(): TextSize {
  return useSyncExternalStore(subscribe, textSize, () => 'normal' as const)
}

// The page wears the choice as soon as a table loads, and takes one made in another tab.
show()
window.addEventListener('storage', (event) => {
  if (event.key === TEXT_SIZE_KEY || event.key === null) changed()
})
