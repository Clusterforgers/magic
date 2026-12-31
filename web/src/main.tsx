import { createRouter, RouterProvider } from '@tanstack/react-router'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import { CrashBoundary, CrashScreen } from './components/CrashScreen'
import { NewPageNote } from './components/NewPageNote'
import { AuthProvider } from './features/auth/AuthProvider'
import { keepWordsUnselected } from './lib/doublePress'
import { routeTree } from './routeTree.gen'
import { ROUTER_OPTIONS } from './routerOptions'

const router = createRouter({ routeTree, ...ROUTER_OPTIONS, defaultErrorComponent: () => <CrashScreen /> })

/** Sends a crash report; the reporter loads only when something crashed, so the entry every page loads stays small. */
function report(error: unknown, info: { componentStack?: string }, caught: boolean): void {
  console.error(error)
  void import('./net/clientErrors')
    .then(({ reportClientError, setRouteSource }) => {
      setRouteSource(() => router.state.matches.at(-1)?.routeId ?? null)
      reportClientError(error, info, caught)
    })
    .catch(() => undefined)
}

declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router
  }
}

const container = document.getElementById('root')
if (!container) throw new Error('missing #root element')

keepWordsUnselected(document)

// Both keep React's own console line, which the browser tests watch for, and send a report the server logs.
createRoot(container, {
  onUncaughtError: (error, info) => report(error, info, false),
  onCaughtError: (error, info) => report(error, info, true),
}).render(
  <StrictMode>
    <CrashBoundary>
      <AuthProvider>
        <RouterProvider router={router} />
        <NewPageNote />
      </AuthProvider>
    </CrashBoundary>
  </StrictMode>,
)
