/**
 * The piles of a seat's pod: its graveyard and exile as two counts side by side over one list of what lies in them, the
 * cards that can be used from there first, each with why. The counts keep their place whatever the list holds.
 */
import { Play, RotateCcw } from 'lucide-react'
import { memo, useCallback, useMemo, useRef, useState } from 'react'
import type { CoachMark } from '@/features/learn/anchors'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId } from '@/protocol/generated'
import type { CommanderChip } from './CommanderChips'
import { PILE_LINE_PX } from './cornerFit'
import { holdersOf } from './exileGroups'
import { useSeatNamer, useViewerSeat } from './names'
import { fitPile, pileRows } from './pileRows'
import type { PileRow, PileZone } from './pileRows'
import { LEGAL_RING, LegalBadge, ZoneMark } from './PodParts'
import { spokenLabel, ZONE_NAME, zoneLabel, zoneOpenLabel, zoneTitle } from './podFigures'
import { usePreviewStore } from './preview'
import { useLegalIds, useMarksStore } from './prompt/marks'
import { useCoarsePointer } from './useCoarsePointer'
import { usePreviewHandlers } from './usePreviewHandlers'
import { SymbolText } from './SymbolText'
import { useStable } from './useStable'
import { useContentBox } from './useZoneFit'
import { ZoneDialog } from './ZoneButton'

/** The heights in px of the list's lines for a mouse, and for a finger, whose lines are 44. */
const HEIGHTS = {
  fine: { line: PILE_LINE_PX.fine, tall: 34, caption: 18 },
  coarse: { line: PILE_LINE_PX.coarse, tall: PILE_LINE_PX.coarse, caption: 18 },
} as const

/** One card of the list: a press plays the card where the game lets the viewer, else it opens the pile it lies in. */
function PileCard({
  row,
  told,
  height,
  open,
  more,
}: {
  row: PileRow
  told: boolean
  height: number
  open: () => void
  /** On the last line drawn, the cards that matter and have none: a press on their count opens their pile. */
  more?: { count: number; open: () => void } | undefined
}) {
  const marks = useMarksStore()
  const preview = usePreviewStore()
  const handlers = usePreviewHandlers(row.id, (from) => {
    // The large picture would jump aside for the question the play asks.
    preview.dismiss()
    if (row.now) marks.select(row.id, from)
    else open()
  })
  const where = row.zone === 'graveyard' ? 'in the graveyard' : 'in exile'
  return (
    <li className="flex items-center">
      <button
        type="button"
        {...handlers}
        data-pile-card={row.id}
        data-legal={row.now || undefined}
        data-use={row.why === '' ? undefined : row.why}
        // What the row shows comes first, so it can be called by it.
        aria-label={[
          row.name,
          row.why,
          row.words === row.why ? '' : row.words,
          where,
          row.now ? 'can be played or used' : '',
        ]
          .filter((part) => part !== '')
          .join(', ')}
        title={row.why === '' ? row.name : `${row.name}: ${row.words}`}
        tabIndex={row.now ? 0 : -1}
        style={{ height }}
        className={cn(
          'flex min-w-0 flex-1 items-center gap-1 rounded-sm px-1 text-left text-xs outline-offset-[-2px] outline-primary hover:bg-foreground/10 focus-visible:outline-2',
          // While the seat can be picked, the lines leave the middle of the pod to that press; the word of the graveyard still opens it.
          !row.now && 'in-data-defender:pointer-events-none',
          row.now
            ? 'bg-primary/15 font-semibold text-foreground'
            : row.why === ''
              ? 'text-muted-foreground'
              : 'text-foreground',
        )}
      >
        <span className="min-w-0 flex-1">
          <span className="line-clamp-1 leading-4 break-words">{row.name}</span>{' '}
          {told ? (
            <span className="line-clamp-1 leading-4 font-normal break-words text-muted-foreground">
              <SymbolText text={row.why} />
            </span>
          ) : null}
        </span>
        {row.now ? (
          <Play aria-hidden="true" className="size-3 shrink-0 fill-current text-primary" />
        ) : row.use && !told ? (
          <RotateCcw aria-hidden="true" className="size-3 shrink-0 text-muted-foreground" />
        ) : null}
      </button>
      {more === undefined ? null : (
        <button
          type="button"
          data-slot="pile-more"
          aria-label={`${more.count} more, opens the list`}
          title={`${more.count} more that can be used or wait: opens the list`}
          onClick={more.open}
          className="relative mr-1 hit-area flex h-5 min-w-8 shrink-0 items-center justify-center rounded-md border border-border-strong text-xs font-semibold tabular-nums outline-offset-[-2px] outline-primary hover:bg-foreground/10 focus-visible:outline-2 pointer-coarse:h-8 pointer-coarse:min-w-11"
        >
          +{more.count}
        </button>
      )}
    </li>
  )
}

interface PileCountProps {
  zone: PileZone | 'command'
  ids: readonly ObjectId[]
  legal: number
  /** The zone's name stands beside its count: the row has the width for it. */
  word?: boolean
  /** What stands for the count: the tax of the commanders in the zone. */
  figure?: string | undefined
  words?: string | undefined
  coach?: CoachMark | undefined
  open: () => void
}

/** The count of one pile over the list, which opens every card in it. */
function PileCount({ zone, ids, legal, word = false, figure, words, coach, open }: PileCountProps) {
  const top = ids.at(-1)
  const name = usePlay((state) => (top === undefined ? undefined : state.objectsById[top]?.name))
  const none = ids.length === 0
  const label = none ? zoneLabel(zone, 0) : zoneOpenLabel(zone, ids.length, legal)
  return (
    <button
      type="button"
      disabled={none}
      aria-haspopup="dialog"
      aria-label={
        figure !== undefined ? `${label}, Tax ${figure}` : word ? label : spokenLabel(zone, ids.length, label)
      }
      title={[zoneTitle(zone, ids.length, legal, name), words].filter(Boolean).join('. ')}
      data-zone={zone}
      data-legal={legal > 0 ? legal : undefined}
      {...coach}
      onClick={open}
      className={cn(
        'relative hit-area flex h-full min-w-0 items-center justify-center gap-1 rounded-md text-sm font-semibold tabular-nums outline-offset-[-2px] outline-primary focus-visible:outline-2',
        !word ? 'flex-1' : zone === 'graveyard' ? 'grow-5 basis-0' : 'grow-4 basis-0',
        // An empty pile opens nothing, so a press on it is one on the pod: it may pick the seat.
        // While the seat can be picked, so is one on a count; the word of the graveyard still opens it for a look.
        none
          ? 'pointer-events-none text-muted-foreground'
          : 'in-data-defender:pointer-events-none hover:bg-foreground/10',
        legal > 0 && LEGAL_RING,
      )}
    >
      <span
        aria-hidden="true"
        data-slot="pile-word"
        className={cn(
          'flex items-center self-stretch text-xs font-medium text-muted-foreground',
          zone === 'graveyard' && !none && 'in-data-defender:pointer-events-auto',
        )}
      >
        {word ? ZONE_NAME[zone] : figure === undefined ? <ZoneMark zone={zone} /> : 'Tax'}
      </span>{' '}
      {figure ?? ids.length}
      {legal > 0 ? <LegalBadge /> : null}
    </button>
  )
}

/** The cards of both piles in the order the pod lists them, with the legal ones of the viewer's prompt. */
function usePileRows(
  graveyard: readonly ObjectId[],
  exile: readonly ObjectId[],
): { rows: readonly PileRow[]; legal: ReadonlySet<ObjectId> } {
  const name = useSeatNamer()
  const viewer = useViewerSeat()
  const all = useMemo(() => [...graveyard, ...exile], [graveyard, exile])
  const legal = useLegalIds(all)
  const rows = usePlay(
    useStable((state) => {
      const holders = exile.length === 0 ? null : holdersOf(Object.values(state.objectsById))
      return pileRows(graveyard, exile, state.objectsById, legal, {
        name,
        viewer,
        holder: (id) => holders?.get(id),
      })
    }),
  )
  return { rows, legal }
}

/** One card a line pod names because it can be used where it lies; `first`: the last chip of its row to give way. */
function PileUse({ row, first }: { row: PileRow; first: boolean }) {
  const marks = useMarksStore()
  const preview = usePreviewStore()
  const play = (from: HTMLElement): void => {
    preview.dismiss()
    marks.select(row.id, from)
  }
  const handlers = usePreviewHandlers(row.id, row.now ? play : undefined)
  const Icon = row.now ? Play : RotateCcw
  const where = row.zone === 'graveyard' ? 'in the graveyard' : 'in exile'
  const words = [`${row.name} ${where}`, row.words].filter((part) => part !== '').join(': ')
  return (
    <button
      type="button"
      {...handlers}
      data-slot="pile-use"
      data-give={first ? '-1' : undefined}
      data-legal={row.now || undefined}
      aria-label={row.now ? `${words}, can be played or used` : words}
      title={words}
      className={cn(
        'relative hit-area flex h-6 pointer-coarse:h-8 max-w-40 pointer-coarse:max-w-32 shrink-0 items-center gap-1 rounded-md px-1.5 text-xs outline-offset-[-2px] outline-primary focus-visible:outline-2',
        row.now ? 'bg-primary/15 font-semibold text-foreground' : 'bg-muted text-foreground',
      )}
    >
      <Icon aria-hidden="true" className={cn('size-3 shrink-0', row.now && 'fill-current text-primary')} />
      <span aria-hidden="true" className="truncate">
        {row.name}
      </span>
    </button>
  )
}

/**
 * The cards of a line pod's graveyard and exile that can be used from there, each by its name. The first that can be used
 * now stays in a crowded row: under a full hand it is the one press to that card.
 */
export const PileUses = memo(function PileUses({
  graveyard,
  exile,
}: {
  graveyard: readonly ObjectId[]
  exile: readonly ObjectId[]
}) {
  const { rows } = usePileRows(graveyard, exile)
  const first = rows.find((row) => row.now)?.id
  return rows
    .filter((row) => row.now || row.use)
    .map((row) => <PileUse key={row.id} row={row} first={row.id === first} />)
})

interface PileListProps {
  owner: string
  rows: readonly PileRow[]
  openOf: Readonly<Record<PileZone, () => void>>
}

/** The cards under the counts, as many as its box holds. Of its own, so a pod whose list comes back measures the new box. */
function PileList({ owner, rows, openOf }: PileListProps) {
  const coarse = useCoarsePointer()
  const box = useRef<HTMLUListElement>(null)
  const room = useContentBox(box)
  const heights = coarse ? HEIGHTS.coarse : HEIGHTS.fine
  // A list that is not measured (a test, a hidden table) shows what matters and a few cards more.
  const fit = fitPile(rows, room?.height ?? 8 * heights.line, heights)
  // The cards without a line are counted for the pile that holds the first of them.
  const drawn = new Set([...fit.graveyard, ...fit.exile].map(({ row }) => row.id))
  const first = rows.find((row) => !drawn.has(row.id))?.zone ?? 'graveyard'
  const last = (fit.exile.at(-1) ?? fit.graveyard.at(-1))?.row.id
  const lines = (zone: PileZone) =>
    fit[zone].map(({ row, told }) => (
      <PileCard
        key={row.id}
        row={row}
        told={told}
        height={told ? heights.tall : heights.line}
        open={openOf[zone]}
        more={fit.more > 0 && row.id === last ? { count: fit.more, open: openOf[first] } : undefined}
      />
    ))
  return (
    <ul
      ref={box}
      aria-label={`Cards in ${owner}'s graveyard and exile`}
      data-slot="pile-list"
      className="-mx-1 min-h-0 flex-1 basis-0 overflow-hidden"
    >
      {lines('graveyard')}
      {fit.exile.length === 0 ? null : (
        <li
          data-slot="pile-caption"
          style={{ height: heights.caption }}
          className="flex items-end gap-1.5 px-1 text-xs leading-4 font-medium text-muted-foreground"
        >
          In exile
          <span aria-hidden="true" className="mb-1.5 h-px flex-1 bg-foreground/15" />
        </li>
      )}
      {lines('exile')}
    </ul>
  )
}

interface SeatPilesProps {
  owner: string
  graveyard: readonly ObjectId[]
  exile: readonly ObjectId[]
  graveyardCoach?: CoachMark | undefined
  /** The commanders beside the piles, where they have no line of their own: the cards of the command zone and the tax. */
  command?: { ids: readonly ObjectId[]; tax: readonly CommanderChip[] } | undefined
  /** The list under the counts is drawn: the pod has room for it (`planPod`). */
  list: boolean
  /** Without the list, a line names the cards that can be used from the piles. */
  names?: boolean
}

/** The cards that can be used from the piles by name, on one line of a pod too low for their list; the counts over it open them. */
function PileNames({ rows }: { rows: readonly PileRow[] }) {
  const used = rows.filter((row) => row.now || row.use).map((row) => row.name)
  if (used.length === 0) return null
  const names = used.join(', ')
  return (
    <p
      data-slot="pile-names"
      title={`Can be used from here: ${names}`}
      className="flex h-4 min-w-0 items-center gap-1 px-1 text-xs leading-4"
    >
      <RotateCcw aria-hidden="true" className="size-3 shrink-0 text-muted-foreground" />
      <span className="sr-only">Can be used from here: </span>
      <span className="sr-only">{names}</span>
      <span aria-hidden="true" className="truncate">
        {used[0]}
      </span>
      {used.length === 1 ? null : (
        <span aria-hidden="true" className="shrink-0 font-semibold tabular-nums">
          +{used.length - 1}
        </span>
      )}
    </p>
  )
}

/** The graveyard and the exile of a seat in its pod column. */
export function SeatPiles({
  owner,
  graveyard,
  exile,
  graveyardCoach,
  command,
  list,
  names = false,
}: SeatPilesProps) {
  const [opened, setOpened] = useState<PileZone | 'command' | null>(null)
  const { rows, legal } = usePileRows(graveyard, exile)
  const openGraveyard = useCallback(() => setOpened('graveyard'), [])
  const openExile = useCallback(() => setOpened('exile'), [])
  const openOf = { graveyard: openGraveyard, exile: openExile }
  const legalIn = (ids: readonly ObjectId[]): number => ids.filter((id) => legal.has(id)).length
  const word = command === undefined && String(graveyard.length).length + String(exile.length).length <= 5
  return (
    <div
      role="group"
      aria-label={`${owner}'s graveyard and exile`}
      data-slot="seat-corner"
      className={cn('flex min-h-0 shrink-0 flex-col', names ? 'gap-0.5' : 'gap-1', list && 'flex-1')}
    >
      <div className="flex h-7 shrink-0 rounded-lg bg-muted/60 ring-1 ring-foreground/10 pointer-coarse:h-9">
        <PileCount
          zone="graveyard"
          ids={graveyard}
          legal={legalIn(graveyard)}
          word={word}
          coach={graveyardCoach}
          open={openGraveyard}
        />
        <span aria-hidden="true" className="my-1.5 w-px bg-foreground/15" />
        <PileCount zone="exile" ids={exile} legal={legalIn(exile)} word={word} open={openExile} />
        {command === undefined ? null : (
          <>
            <span aria-hidden="true" className="my-1.5 w-px bg-foreground/15" />
            <PileCount
              zone="command"
              ids={command.ids}
              legal={0}
              figure={command.tax.find((chip) => chip.figure !== '')?.figure}
              words={command.tax.map((chip) => chip.words).join('. ')}
              open={() => setOpened('command')}
            />
          </>
        )}
      </div>
      {list ? (
        <PileList owner={owner} rows={rows} openOf={openOf} />
      ) : names ? (
        <PileNames rows={rows} />
      ) : null}
      {(['graveyard', 'exile', ...(command === undefined ? [] : (['command'] as const))] as const).map(
        (zone) => (
          <ZoneDialog
            key={zone}
            zone={zone}
            owner={owner}
            ids={zone === 'graveyard' ? graveyard : zone === 'exile' ? exile : (command?.ids ?? [])}
            open={opened === zone}
            onOpenChange={(open) => setOpened(open ? zone : null)}
          />
        ),
      )}
    </div>
  )
}
