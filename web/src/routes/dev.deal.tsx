import { createFileRoute, notFound } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'
import { parseDevDealSearch } from '@/features/table/deal/dealSearch'
import { unreadSearch } from '@/lib/unreadSearch'

// `import.meta.env.DEV` is fixed at build time, so in a production build this is `null` and the dynamic import
// is dead code that never reaches the bundle.
const DevDeal = import.meta.env.DEV
  ? lazy(() =>
      import('@/features/table/deal/DevDealRoute').then((module) => ({
        default: module.DevDealRoute,
      })),
    )
  : null

export const Route = createFileRoute('/dev/deal')({
  validateSearch: import.meta.env.DEV ? parseDevDealSearch : unreadSearch,
  beforeLoad: () => {
    if (DevDeal === null) throw notFound()
  },
  component: () =>
    DevDeal === null ? null : (
      <Suspense fallback={null}>
        <DevDeal />
      </Suspense>
    ),
})
