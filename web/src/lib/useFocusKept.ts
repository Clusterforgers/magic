/** Keeps a keyboard user's place when the control they stand on leaves the page, is shut for a moment or opened a window. */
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

/** Nothing on the page has the focus. */
const nowhere = (): boolean => document.activeElement === document.body || document.activeElement === null

/** Whether a window lies over the page: it looks after the focus itself. */
const covered = (root: HTMLElement): boolean =>
  [...document.querySelectorAll('[role="dialog"], [role="alertdialog"]')].some((one) => !root.contains(one))

/** Whether `control` is in the page and can take the focus. */
const open = (control: Element): control is HTMLElement =>
  control instanceof HTMLElement && control.isConnected && !control.matches(':disabled')

/**
 * While `active`: the focused control inside `within` keeps its place. When it is taken off the page and nothing else
 * takes the focus, the nearest box around it that remains does, so Tab goes on from there and a screen reader stays at
 * its place. So it is when the control is shut while its press is under way, and when the window it opened closes; once it
 * is open again it has the focus back. A new page (`page` changes) starts at its top.
 */
export function useFocusKept(within: RefObject<HTMLElement | null>, page: string, active: boolean): void {
  useEffect(() => {
    const root = within.current
    if (root === null || !active) return
    /** The control with the focus and the boxes around it, from the inside out. */
    let around: Element[] = []
    /** The box that has the focus until the control is open again. */
    let held: Element | null = null
    let frame = 0
    const remember = (event: FocusEvent): void => {
      if (event.target === held) return
      held = null
      around = []
      for (let at = event.target; at instanceof Element && at !== root; at = at.parentElement) around.push(at)
    }
    // A control that leaves the page blurs too in some browsers: only one that stays open has given the focus away, and
    // not to a window over the page, which gives it back.
    const forget = (): void => {
      window.setTimeout(() => {
        const [control] = around
        if (control === undefined || !open(control) || document.activeElement === control) return
        if (nowhere() || root.contains(document.activeElement)) around = []
      })
    }
    const look = (): void => {
      if (around[0] === undefined || frame !== 0) return
      if (!nowhere() && document.activeElement !== held) return
      // What takes the focus itself (a heading, the field of a form) does so within a frame or two.
      frame = window.requestAnimationFrame(() => {
        frame = window.requestAnimationFrame(() => {
          frame = 0
          const [control, ...boxes] = around
          if (control === undefined || covered(root) || (!nowhere() && document.activeElement !== held))
            return
          if (open(control)) {
            held = null
            control.focus({ preventScroll: true })
            return
          }
          const left = boxes.find((one) => one.isConnected) ?? root
          // A control that is only shut comes back: its place is kept for it.
          if (!control.isConnected) around = []
          if (left === document.activeElement || !(left instanceof HTMLElement)) return
          held = left
          hold(left)
        })
      })
    }
    const watcher = new MutationObserver(look)
    watcher.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['disabled'] })
    // A window over the page leaves beside it.
    const windows = new MutationObserver(look)
    windows.observe(document.body, { childList: true })
    root.addEventListener('focusin', remember)
    root.addEventListener('focusout', forget)
    return () => {
      watcher.disconnect()
      windows.disconnect()
      window.cancelAnimationFrame(frame)
      root.removeEventListener('focusin', remember)
      root.removeEventListener('focusout', forget)
    }
  }, [within, page, active])
}
