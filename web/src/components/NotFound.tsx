import { Link } from '@tanstack/react-router'
import { CompassIcon } from 'lucide-react'
import { usePageTitle } from '@/hooks/usePageTitle'
import { EmptyState } from './EmptyState'
import { PageShell } from './PageShell'
import { buttonVariants } from './ui/button'

/** What an address without a page shows: that it leads nowhere, and the way back to Play. */
export function NotFound() {
  usePageTitle('Page not found')
  return (
    <PageShell width="narrow">
      <EmptyState
        as="h1"
        icon={CompassIcon}
        title="Page not found"
        action={
          <Link to="/" className={buttonVariants()}>
            Back to Play
          </Link>
        }
      >
        This address leads nowhere. The link may be old or cut off.
      </EmptyState>
    </PageShell>
  )
}
