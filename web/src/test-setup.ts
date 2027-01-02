import './test-utils/renderCount'
import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach } from 'vitest'
import { dropKept, keptDecks } from '@/features/builder/keptDraft'
import { dropTyped } from '@/features/decks/typedDeck'
import { toReadClient } from '@/features/reads/useToReadCount'
import { listCache } from '@/net/listCache'
import { lexiconStore } from '@/features/table/lexicon/lexiconStore'
import { tourStore } from '@/features/table/tour/tourStore'
import { forgetSwallowed } from '@/lib/swallow'
import { FULL_CONTROL_KEY, resetFlowPrefs } from '@/play/flowPrefs'
import { scaled } from '@/test-utils/loadFactor'
import { guardRenderLoops } from '@/test-utils/renderLoopGuard'

// A component that sets state in a loop fails its test, as it would blank the page in a game (React #185).
const renderLoops = guardRenderLoops()
afterEach(() => {
  const found = renderLoops.take()
  if (found.length > 0) throw new Error(`A component looped its renders:\n${found.join('\n')}`)
})

// Vitest runs without globals, so Testing Library cannot register its own cleanup.
afterEach(cleanup)

// A press that is being swallowed belongs to the test that made it.
afterEach(forgetSwallowed)

// The nav badge's count is cached per account, and the fake accounts have the same ids in every test.
afterEach(() => toReadClient.clear())

// The deck chooser's lists are cached per client, and some tests share one fake client.
afterEach(() => listCache.clear())

// The table tour and the lexicon are one per page, so every test leaves them shut.
afterEach(() => {
  tourStore.setState({ step: null })
  lexiconStore.setState({ open: false, query: '', kind: 'all' })
})

// A held Full Control saved by one test would be asked for at every later Welcome, so each test starts without it.
afterEach(() => {
  try {
    window.localStorage.removeItem(FULL_CONTROL_KEY)
  } catch {
    // No storage, nothing kept.
  }
  resetFlowPrefs()
})

// The changes a builder keeps belong to the test that made them: the fake decks have the same ids in every test.
afterEach(() => {
  for (const deck of keptDecks()) dropKept(deck)
  dropTyped('new')
  dropTyped('import')
})

// `waitFor` and `findBy*` give up after 1 s by default, which a machine running several test suites can exceed.
configure({ asyncUtilTimeout: scaled(4000) })

// jsdom logs "not implemented" for every scroll the router restores on navigation.
window.scrollTo = () => undefined
