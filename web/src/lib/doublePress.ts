/** What keeps the selection of its own words. */
const FIELD = 'input, textarea, select, [contenteditable]'

/** The text nearest to a point, as the browsers tell it. */
function textAt(page: Document, x: number, y: number): Node | null {
  if (typeof page.caretPositionFromPoint === 'function')
    return page.caretPositionFromPoint(x, y)?.offsetNode ?? null
  return typeof page.caretRangeFromPoint === 'function'
    ? (page.caretRangeFromPoint(x, y)?.startContainer ?? null)
    : null
}

/** Whether words that can be selected are drawn under the point. */
function wordsAt(page: Document, x: number, y: number): boolean {
  const node = textAt(page, x, y)
  const element = node?.nodeType === Node.TEXT_NODE ? node.parentElement : null
  if (element === null || element === undefined || getComputedStyle(element).userSelect === 'none')
    return false
  const box = element.getBoundingClientRect()
  return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom
}

/**
 * Lets a double press select only words that lie under it. The label of a control cannot be selected, so the browser
 * selects the next text of the page instead: a pass button pressed twice marked the log blue. Returns what lets go.
 */
export function keepWordsUnselected(page: Document): () => void {
  const onDown = (event: MouseEvent): void => {
    if (event.detail < 2 || !(event.target instanceof Element) || event.target.closest(FIELD) !== null) return
    if (!wordsAt(page, event.clientX, event.clientY)) event.preventDefault()
  }
  page.addEventListener('mousedown', onDown)
  return () => page.removeEventListener('mousedown', onDown)
}
