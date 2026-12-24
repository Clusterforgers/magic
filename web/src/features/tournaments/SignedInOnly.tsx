import { Navigate } from '@tanstack/react-router'
import { ServerOffIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { EmptyState } from '@/components/EmptyState'
import { Loading } from '@/components/Loading'
import { Skeleton } from '@/components/ui/skeleton'
import { useAuth } from '@/features/auth/context'

interface SignedInOnlyProps {
  next: string
  /** What the page is for, as its sentences call it. */
  what?: 'tournaments' | 'delves'
  children: ReactNode
}

/** Shows `children` to a signed-in player; sends anybody else to sign in and back to `next`. */
export function SignedInOnly({ next, what = 'tournaments', children }: SignedInOnlyProps) {
  const status = useAuth((state) => state.status)
  if (status === 'loading') {
    return (
      <Loading label="Checking your sign-in…">
        <Skeleton className="h-8 w-40" />
      </Loading>
    )
  }
  if (status === 'signed-out') {
    return (
      <>
        <Navigate to="/login" search={{ next }} replace />
        <p role="status" className="text-sm text-muted-foreground">
          You need to sign in for {what}. Taking you to the sign-in page…
        </p>
      </>
    )
  }
  if (status === 'unavailable') {
    return (
      <EmptyState icon={ServerOffIcon} title={`No ${what} here`}>
        This server has no accounts, so it runs no {what}.
      </EmptyState>
    )
  }
  return <>{children}</>
}
