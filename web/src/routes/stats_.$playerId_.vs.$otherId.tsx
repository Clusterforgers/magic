import { createFileRoute } from '@tanstack/react-router'
import { VersusPage } from '@/features/stats/VersusPage'

export const Route = createFileRoute('/stats_/$playerId_/vs/$otherId')({
  component: function VersusRoute() {
    const { playerId, otherId } = Route.useParams()
    return <VersusPage user={playerId} other={otherId} />
  },
})
