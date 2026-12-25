/** The body of a pile's list (`ZoneDialog`): its cards, most recent first; a graveyard's under what can be used from there, an exile's under who may play them and what holds them. */
import { useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { BossSatchelView, ObjectId } from '@/protocol/generated'
import { CardRow } from './CardRow'
import { SatchelMarks } from './campaign/SatchelMarks'
import { exileGroups, holdersOf } from './exileGroups'
import type { ExileGroup } from './exileGroups'
import { useSeatNamer, useViewerSeat } from './names'
import { cardTypesOf, graveyardGroups } from './pileRows'
import type { ListedZone } from './ZoneButton'

/** The cards in groups, each under its title; one group without a title is a plain row. */
function Groups({ groups, label }: { groups: readonly ExileGroup[]; label: string }) {
  const [first] = groups
  if (first === undefined) return null
  if (first.title === '') return <CardRow ids={first.ids} label={label} size="normal" />
  // Small groups stand side by side, so a pile of many groups needs little scrolling.
  return (
    <div className="flex flex-wrap items-start gap-x-6 gap-y-3 max-sm:gap-x-4">
      {groups.map((group) => (
        <section key={group.key} data-slot="pile-group" className="max-w-full">
          {/* On a phone the heading of one card is narrow, so two such groups share a row. */}
          <h3
            className={cn(
              'max-w-72 text-sm font-semibold text-balance',
              group.ids.length === 1 && 'max-sm:max-w-34',
            )}
          >
            {group.title}
          </h3>
          <CardRow ids={group.ids} label={group.title} size="normal" />
        </section>
      ))}
    </div>
  )
}

function ExileRows({ ids, label }: { ids: readonly ObjectId[]; label: string }) {
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const objectsById = usePlay((state) => state.objectsById)
  const groups = useMemo(() => {
    const holders = holdersOf(Object.values(objectsById))
    return exileGroups(
      ids.map((id) => objectsById[id] ?? { id }),
      { name, viewer, holder: (id) => holders.get(id) },
    )
  }, [ids, objectsById, name, viewer])
  return <Groups groups={groups} label={label} />
}

function GraveyardRows({ ids, label }: { ids: readonly ObjectId[]; label: string }) {
  const objectsById = usePlay((state) => state.objectsById)
  const cards = useMemo(() => ids.map((id) => objectsById[id] ?? { id }), [ids, objectsById])
  const types = cardTypesOf(cards)
  return (
    <>
      {types.length === 0 ? null : (
        <p data-slot="pile-types" className="text-sm text-muted-foreground">
          {types.length === 1 ? '1 card type' : `${types.length} card types`}:{' '}
          {types.join(', ').toLowerCase()}.
        </p>
      )}
      <Groups groups={graveyardGroups(cards)} label={label} />
    </>
  )
}

/** The cards of `zone`, in the order they are given; a boss's Satchel cards with their marks under them. */
export function ZoneList({
  zone,
  ids,
  label,
  marks,
}: {
  zone: ListedZone
  ids: readonly ObjectId[]
  label: string
  marks?: readonly BossSatchelView[]
}) {
  if (zone === 'exile') return <ExileRows ids={ids} label={label} />
  if (zone === 'graveyard') return <GraveyardRows ids={ids} label={label} />
  return (
    <>
      <CardRow ids={ids} label={label} size="normal" />
      {zone === 'satchel' && marks !== undefined && marks.length > 0 ? <SatchelMarks cards={marks} /> : null}
    </>
  )
}
