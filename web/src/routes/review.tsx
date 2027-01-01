import { createFileRoute } from '@tanstack/react-router'
import { parseReadSearch, targetOf } from '@/features/reads/search'
import { ReadPage } from '@/features/reads/ReadPage'

function ReviewRoute() {
  const search = Route.useSearch()
  return <ReadPage target={targetOf(search)} />
}

export const Route = createFileRoute('/review')({ validateSearch: parseReadSearch, component: ReviewRoute })
