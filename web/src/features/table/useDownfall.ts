import { useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { shortCard } from '@/lib/shortCard'
import type { ObjectId } from '@/protocol/generated'
import type { CommanderDestination } from './commander'
import { downfall } from './downfall'
import { useVoicedNamer } from './names'

/** What took `object` from the battlefield, or would put it `instead`, in the viewer's words; null where the log no longer tells. */
export function useDownfall(object: ObjectId, instead: CommanderDestination | null): string | null {
  const log = usePlay((state) => state.log)
  const objects = usePlay((state) => state.objectsById)
  const logNames = usePlay((state) => state.logNames)
  const seat = useVoicedNamer()
  return useMemo(
    () =>
      downfall(log, object, instead, {
        seat,
        card: (id) => shortCard(objects[id]?.name || logNames[id] || 'a card'),
        holder: (id) => objects[id]?.controller ?? objects[id]?.owner,
      }),
    [log, objects, logNames, seat, object, instead],
  )
}
