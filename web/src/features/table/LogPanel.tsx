import { anchor } from '@/features/learn/anchors'
import { memo, useLayoutEffect, useMemo, useRef } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { usePlay } from '@/features/game/gameContext'
import { KeywordText } from './KeywordLater'

/** The words of a log line between its symbols, keywords marked. */
const keywords = (text: string) => <KeywordText text={text} />
import { cn } from '@/lib/utils'
import { foldLog } from './logFold'
import { fighterOf } from './fighter'
import type { FoldedLine } from './logFold'
import { useSeatNamer, useViewerSeat } from './names'
import { knownDoorFaces, usePrintedVersion } from './printed'
import { doorNameOf } from './rooms'
import { SeatDot } from './PodParts'
import { bossOwner } from './campaign/bossAbilities'
import { SymbolText } from './SymbolText'

/** The card types of a permanent card: what a spell of another type is not. */
const PERMANENT_TYPES = ['Artifact', 'Battle', 'Creature', 'Enchantment', 'Land', 'Planeswalker']

const LogLine = memo(function LogLine({ line }: { line: FoldedLine }) {
  const { text, minor, passed, spoken, manual, kind } = line
  return (
    <li
      data-manual={manual}
      data-kind={kind}
      className={cn(
        'min-w-0 px-1 py-0.5 [overflow-wrap:anywhere]',
        kind === 'turn' &&
          'mt-2 border-t border-border pt-2 font-semibold first:mt-0 first:border-t-0 first:pt-0.5',
        kind === 'step' && 'pt-1.5 pb-0 text-xs font-medium tracking-wide uppercase',
        kind === 'since' && 'border-l-2 border-primary bg-primary/10 pl-2',
        minor && 'text-muted-foreground',
        passed.length > 0 && 'flex items-center gap-1.5',
      )}
    >
      {passed.length === 0 ? null : (
        <span data-slot="log-seats" className="flex shrink-0 items-center gap-0.5">
          {passed.map((seat) => (
            <SeatDot key={seat} seat={seat} />
          ))}
        </span>
      )}
      <span className="min-w-0">
        <SymbolText text={text} words={keywords} />
      </span>
      {spoken === '' ? null : <span className="sr-only">: {spoken}</span>}
    </li>
  )
})

// Within this many pixels of the bottom the log follows new lines; further up it stays where the reader is.
const FOLLOW_SLACK = 24

/**
 * The game log: one sentence for every event worth one and one line for each round of passes (`foldLog`), oldest
 * first, following the newest line unless scrolled up.
 */
export function LogPanel() {
  const log = usePlay((state) => state.log)
  const objects = usePlay((state) => state.objectsById)
  const logNames = usePlay((state) => state.logNames)
  const seat = useSeatNamer()
  const viewer = useViewerSeat()
  const printedVersion = usePrintedVersion()
  const players = usePlay((state) => state.view?.players)
  const teams = usePlay((state) => state.view?.house_rules?.teams)
  const seats = usePlay(
    useShallow(
      (state) =>
        state.view?.players.filter((player) => player.lost === null).map((player) => player.seat) ?? [],
    ),
  )
  const lines = useMemo(
    () =>
      foldLog(
        log,
        {
          seat,
          card: (id) => objects[id]?.name || logNames[id] || 'a card',
          owner: (id) => objects[id]?.owner,
          ability: (id) => objects[id]?.source,
          granter: (id) => objects[id]?.granter,
          permanent: (id) => objects[id]?.types.some((type) => PERMANENT_TYPES.includes(type)) ?? false,
          door: (id, at) => {
            const room = objects[id]
            return doorNameOf(room, at, room === undefined ? undefined : knownDoorFaces(room))
          },
          clauses: (id) => objects[id]?.manual?.map((clause) => clause.text) ?? [],
          fighter: fighterOf(teams, (id) => objects[id]),
          boss: (id) => bossOwner(objects[id], players, seat),
        },
        { seats, players, viewer },
      ),
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- `printedVersion` tells that `knownDoorFaces` learned a card
    [log, objects, logNames, seat, seats, players, teams, viewer, printedVersion],
  )
  const scroller = useRef<HTMLDivElement>(null)
  const following = useRef(true)
  // Keyed on the newest line, not the count: a full log (`LOG_LIMIT`) keeps its length while lines arrive.
  const newest = lines.at(-1)?.seq
  useLayoutEffect(() => {
    const element = scroller.current
    if (element !== null && following.current) element.scrollTop = element.scrollHeight
  }, [newest])
  return (
    <div
      ref={scroller}
      role="log"
      aria-label="Game log"
      {...anchor('log')}
      aria-live="off"
      tabIndex={0}
      onScroll={(event) => {
        const { scrollHeight, scrollTop, clientHeight } = event.currentTarget
        following.current = scrollHeight - scrollTop - clientHeight < FOLLOW_SLACK
      }}
      className="h-full overflow-y-auto rounded-md px-1 text-sm outline-primary focus-visible:outline-2"
    >
      {lines.length === 0 ? (
        <p className="p-2 text-muted-foreground">Nothing has happened yet.</p>
      ) : (
        <ol className="grid">
          {lines.map((line) => (
            <LogLine key={line.seq} line={line} />
          ))}
        </ol>
      )}
    </div>
  )
}
