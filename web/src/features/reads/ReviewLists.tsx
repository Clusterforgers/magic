import { Link } from '@tanstack/react-router'
import type { ReviewTarget } from '@/lib/toRead'
import { cn } from '@/lib/utils'

/** The lists of `/review` that belong to no one deck, the share of the week first. */
const LISTS = [
  { id: 'share', label: 'Your week', search: {} },
  { id: 'mine', label: 'In your decks', search: { mine: true as const } },
  { id: 'all', label: 'Every card', search: { all: true as const } },
] as const

/** The way between the lists of `/review`; nothing while one deck or precon is reviewed. */
export function ReviewLists({ target }: { target: ReviewTarget | null }) {
  if (target !== null && ('deck' in target || 'precon' in target)) return null
  const here = target === null ? 'all' : 'share' in target ? 'share' : 'mine'
  return (
    <nav aria-label="Lists of cards" data-slot="review-lists">
      <ul className="flex flex-wrap gap-1">
        {LISTS.map((list) => (
          <li key={list.id}>
            <Link
              to="/review"
              search={list.search}
              // The page says which list is open: the router would call every address under /review the current one.
              activeOptions={{ exact: true, includeSearch: true }}
              aria-current={list.id === here ? 'page' : undefined}
              className={cn(
                'inline-flex min-h-8 items-center rounded-md px-3 text-sm font-medium',
                list.id === here
                  ? 'bg-accent text-foreground'
                  : 'text-muted-foreground hover:text-foreground',
              )}
            >
              {list.label}
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  )
}
