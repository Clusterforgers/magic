import { test as base } from '@playwright/test'
import type { BrowserContext, Page } from '@playwright/test'
import { RENDER_LOOP } from '../src/test-utils/renderLoopGuard'

export { expect } from '@playwright/test'

/** Collects every render-loop message of the pages of `context` into `found`. */
function guard(context: BrowserContext, found: string[]): void {
  const watch = (page: Page): void => {
    page.on('console', (message) => {
      if (RENDER_LOOP.test(message.text())) found.push(`${page.url()}: ${message.text().slice(0, 2000)}`)
    })
    page.on('pageerror', (error) => {
      const text = `${error.message}\n${error.stack ?? ''}`
      if (RENDER_LOOP.test(text)) found.push(`${page.url()}: ${text.slice(0, 2000)}`)
    })
  }
  for (const page of context.pages()) watch(page)
  context.on('page', watch)
}

/**
 * Playwright's `test` with two changes. Every browser context a test opens is closed when the test ends, passed or
 * failed: a context left open keeps its pages live (sockets, polls, animations) in the worker's one browser for every
 * later spec of the run, so a full run slows down where a spec alone does not. And a test fails when any of its pages
 * logs a render loop (`RENDER_LOOP`), which a page survives only as a blank screen. Every spec imports `test` from here.
 */
export const test = base.extend<{ closesContexts: undefined }>({
  context: async ({ context }, run) => {
    const found: string[] = []
    guard(context, found)
    await run(context)
    if (found.length > 0) throw new Error(`A page looped its renders:\n${found.join('\n')}`)
  },
  closesContexts: [
    async ({ browser }, run) => {
      const before = new Set(browser.contexts())
      const found: string[] = []
      const newContext = browser.newContext.bind(browser)
      browser.newContext = async (...args) => {
        const context = await newContext(...args)
        guard(context, found)
        return context
      }
      try {
        await run(undefined)
      } finally {
        browser.newContext = newContext
      }
      // Torn down after Playwright's own `context`, so what is left is what the test opened and did not close.
      const left = browser.contexts().filter((context) => !before.has(context))
      await Promise.all(left.map((context) => context.close()))
      if (found.length > 0) throw new Error(`A page looped its renders:\n${found.join('\n')}`)
    },
    { auto: true },
  ],
})
