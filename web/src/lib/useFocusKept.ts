/** Keeps a keyboard user's place when the control they stand on leaves the page ("Retry" once the list loads again). */
import { useEffect } from 'react'
import type { RefObject } from 'react'

/** Marks a box that holds the focus for a control that left, which has no outline (`index.css`). */
const HELD = 'data-focus-held'

/** Focuses `box`, which may be no control, until the focus moves on. */
function hold(box: HTMLElement): void {
  const own = box.hasAttribute('tabindex')
  if (!own) box.tabIndex = -1
  box.setAttribute(HELD, '')
  box.addEventListener(
    'blur',
    () => {
      box.removeAttribute(HELD)
      if (!own) box.removeAttribute('tabindex')
    },
    { once: true },
  )
  box.focus({ preventScroll: true })
}

/**
 * While `active`: when the focused control inside `within` is taken off the page and nothing else takes the focus, the
 * nearest box around it that remains does, so Tab goes on from there and a screen reader stays at its place. A new
 * page (`page` changes) starts at its top.
 */
export function useFocusKept(within: RefObject<HTMLElement | null>, page: string, active: boolean): void {
  useEffect(() => {
    const root = within.current
    if (root === null || !active) return
    let around: Element[] = []
    let frame = 0
    const remember = (event: FocusEvent): void => {
      around = []
      for (let at = event.target; at instanceof Element && at !== root; at = at.parentElement) around.push(at)
    }
    // A control that leaves the page blurs too in some browsers: only one that stays has given the focus away.
    const forget = (): void => {
      window.setTimeout(() => {
        if (around[0]?.isConnected === true && document.activeElement !== around[0]) around = []
      })
    }
    const look = (): void => {
      if (around[0] === undefined || around[0].isConnected || frame !== 0) return
      // What takes the focus itself (a heading, the field of a form) does so within a frame or two.
      frame = window.requestAnimationFrame(() => {
        frame = window.requestAnimationFrame(() => {
          frame = 0
          const left = around.find((one) => one.isConnected) ?? root
          around = []
          if (document.activeElement === document.body && left instanceof HTMLElement) hold(left)
        })
      })
    }
    const watcher = new MutationObserver(look)
    watcher.observe(root, { childList: true, subtree: true })
    root.addEventListener('focusin', remember)
    root.addEventListener('focusout', forget)
    return () => {
      watcher.disconnect()
      window.cancelAnimationFrame(frame)
      root.removeEventListener('focusin', remember)
      root.removeEventListener('focusout', forget)
    }
  }, [within, page, active])
}
