import { QueryClient } from '@tanstack/react-query'

/** The query client of the feedback lists, named by the hooks themselves, so the window works over any page. */
export const feedbackClient = new QueryClient({
  defaultOptions: { queries: { retry: false, staleTime: 30_000, refetchOnWindowFocus: false } },
})

/** The writer's own list. */
export const mineKey = (account: string) => ['feedback', 'mine', account] as const
/** The planned titles as this account sees them. */
export const plannedKey = (account: string) => ['feedback', 'planned', account] as const
/** Everything the admin's page shows. */
export const ADMIN_KEY = ['feedback', 'admin'] as const
