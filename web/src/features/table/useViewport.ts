import { useEffect, useMemo, useState } from 'react'
import type { Viewport } from './layout'

function readWindow(): Viewport {
  return { width: window.innerWidth, height: window.innerHeight }
}

/**
 * The table's room in CSS px: the window less the `foot` px under it that belong to the page, kept current while the
 * window is resized or turned; a caller may fix a window size instead.
 */
export function useViewport(fixed?: Viewport, foot = 0): Viewport {
  const [size, setSize] = useState(readWindow)
  useEffect(() => {
    if (fixed !== undefined) return
    const update = (): void => {
      const next = readWindow()
      setSize((was) => (was.width === next.width && was.height === next.height ? was : next))
    }
    window.addEventListener('resize', update)
    // The window may have changed between the render and this effect.
    update()
    return () => window.removeEventListener('resize', update)
  }, [fixed])
  const { width, height } = fixed ?? size
  return useMemo(() => ({ width, height: height - foot }), [width, height, foot])
}
