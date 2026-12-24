import { createRootRoute } from '@tanstack/react-router'
import { AppShell } from '@/components/AppShell'
import { NotFound } from '@/components/NotFound'

export const Route = createRootRoute({ component: AppShell, notFoundComponent: NotFound })
