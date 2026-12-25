import { createFileRoute, notFound } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'

// Dead code in a production build, as `/dev/lobby` is: the fixture never reaches the bundle.
const DevStats = import.meta.env.DEV
  ? lazy(() =>
      import('@/features/stats/dev/DevStatsRoute').then((module) => ({ default: module.DevStatsRoute })),
    )
  : null

type DevSearch = Partial<Record<'look' | 'page' | 'who' | 'other' | 'games' | 'state', string>>

export const Route = createFileRoute('/dev/stats')({
  validateSearch: (search: Record<string, unknown>): DevSearch =>
    Object.fromEntries(Object.entries(search).filter(([, value]) => typeof value === 'string')),
  beforeLoad: () => {
    if (DevStats === null) throw notFound()
  },
  component: () =>
    DevStats === null ? null : (
      <Suspense fallback={null}>
        <DevStats />
      </Suspense>
    ),
})
