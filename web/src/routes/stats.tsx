import { createFileRoute } from '@tanstack/react-router'
import { CirclePage } from '@/features/stats/CirclePage'

export const Route = createFileRoute('/stats')({ component: () => <CirclePage /> })
