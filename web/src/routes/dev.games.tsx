import { createFileRoute, notFound } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'
import { parseDevGamesSearch } from '@/features/games/dev/gamesSearch'
import { unreadSearch } from '@/lib/unreadSearch'

// `import.meta.env.DEV` is fixed at build time, so in a production build this is `null` and the dynamic import
// (with the fixture behind it) is dead code that never reaches the bundle.
const DevGames = import.meta.env.DEV
  ? lazy(() =>
      import('@/features/games/dev/DevGamesRoute').then((module) => ({
        default: module.DevGamesRoute,
      })),
    )
  : null

export const Route = createFileRoute('/dev/games')({
  validateSearch: import.meta.env.DEV ? parseDevGamesSearch : unreadSearch,
  beforeLoad: () => {
    if (DevGames === null) throw notFound()
  },
  component: () =>
    DevGames === null ? null : (
      <Suspense fallback={null}>
        <DevGames />
      </Suspense>
    ),
})
