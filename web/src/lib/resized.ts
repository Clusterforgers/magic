/**
 * A resize observer that stays silent while nothing changed its size: the browser reports every box it starts to watch,
 * so a list whose parts are watched afresh would be measured a second time for nothing.
 */
export function resizeWatch(onResize: () => void): ResizeObserver | null {
  if (typeof ResizeObserver !== 'function') return null
  const known = new WeakMap<Element, string>()
  return new ResizeObserver((entries) => {
    let changed = false
    for (const { target, contentRect } of entries) {
      const size = `${contentRect.width}x${contentRect.height}`
      if (known.get(target) === size) continue
      known.set(target, size)
      changed = true
    }
    if (changed) onResize()
  })
}
