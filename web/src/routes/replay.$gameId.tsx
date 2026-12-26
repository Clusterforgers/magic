import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { useCallback, useState } from 'react'
import { ReplayPage } from '@/features/replay/ReplayPage'
import { parseReplaySearch } from '@/features/replay/place'
import type { ReplaySearch } from '@/features/replay/place'

export const Route = createFileRoute('/replay/$gameId')({
  validateSearch: parseReplaySearch,
  component: function ReplayRoute() {
    const { gameId } = Route.useParams()
    return <AtPlace key={gameId} game={gameId} search={Route.useSearch()} />
  },
})

/** The page of one replay: it opens at the place of the address, which follows the viewer from then on. */
function AtPlace({ game, search }: { game: string; search: ReplaySearch }) {
  const navigate = useNavigate()
  const [place] = useState(search)
  const onPlace = useCallback(
    (next: ReplaySearch) => {
      void navigate({
        to: '/replay/$gameId',
        params: { gameId: game },
        search: next,
        replace: true,
        resetScroll: false,
      })
    },
    [navigate, game],
  )
  return <ReplayPage game={game} place={place} onPlace={onPlace} />
}
