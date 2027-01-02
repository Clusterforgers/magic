import { createFileRoute } from '@tanstack/react-router'
import { PreconsPage } from '@/features/precons/PreconsPage'

export const Route = createFileRoute('/precons')({
  validateSearch: (search: Record<string, unknown>): { deck?: string } =>
    typeof search.deck === 'string' ? { deck: search.deck } : {},
  component: Precons,
})

function Precons() {
  return <PreconsPage opened={Route.useSearch().deck} />
}
