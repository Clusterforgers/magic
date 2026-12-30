import { createFileRoute, notFound } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'

// `import.meta.env.DEV` is fixed at build time, so in a production build this is `null` and the dynamic import is dead
// code that never reaches the bundle.
const DevAsks = import.meta.env.DEV
  ? lazy(() => import('@/features/table/dev/DevAsks').then((module) => ({ default: module.DevAsks })))
  : null

export const Route = createFileRoute('/dev/asks')({
  beforeLoad: () => {
    if (DevAsks === null) throw notFound()
  },
  component: () =>
    DevAsks === null ? null : (
      <Suspense fallback={null}>
        <DevAsks />
      </Suspense>
    ),
})
