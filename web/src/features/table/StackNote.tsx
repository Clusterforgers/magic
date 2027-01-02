import { useContext, useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { teamOf } from '@/lib/teams'
import { HomeSlotsContext } from './prompt/useDecisionHome'
import { useSeatNamer, useViewerSeat } from './names'
import { seatCountOf } from './selectors'
import { SideContext } from './sideContext'
import { groupStack } from './stackGroups'
import { useNews } from './news'
import { RecapWords, useRecap } from './RecapWords'
import type { RecapItem } from './recap'
import { useParts } from './later'
import { ownedTargets } from './stackNote'
import type { StackWords } from './stackWords'
import { SymbolText } from './SymbolText'
import { useIsReplay } from './tableOptions'
import { useStackEntries } from './useStackEntries'
import { useWatching } from './watching/useWatching'

/**
 * Whether the dock says what the top ability does (`StackNote`), so its chip need not: on a phone, but in a replay, whose
 * dock holds its own controls, and beside the sides a spectator of a phone on its side chooses from.
 */
export function useStackNoted(): boolean {
  const slots = useContext(HomeSlotsContext)
  const replay = useIsReplay()
  const watching = useWatching()
  return slots?.small === true && !replay && (watching === null || slots.phone)
}

const NO_OBJECTS: Readonly<Record<ObjectId, ObjectView>> = {}

/** What a phone's note says of the stack. */
interface NoteWords extends StackWords {
  /**
   * Whose the top item is and whose card it aims at ("Di → Cy's Hill Giant"), where more than two play. The chip says it
   * too, but in the room a strip has, and a window of revealed cards may lie over it. A spell that aims at nothing has none.
   */
  lead: string
  /** What cost the viewer life or a permanent since they last chose, and by what (`happenedSince`), the newest first. */
  cost: string
  /** What the others' turns held, from the start of the viewer's own to their first play; it says the cost too. */
  recap: readonly RecapItem[]
}

const NO_WORDS: NoteWords = { lead: '', says: '', next: '', cost: '', recap: [] }

/** The words of `happenedSince` for the viewer of a phone; none for who only watches. */
function useCost(noted: boolean): string {
  const parts = useParts()
  const news = useNews()
  const viewer = useViewerSeat()
  const watching = useWatching() !== null
  const name = useSeatNamer()
  const told = noted && !watching && viewer !== null
  const teams = usePlay((state) => state.view?.house_rules?.teams)
  const objects = usePlay((state) => (told ? state.objectsById : NO_OBJECTS))
  const logNames = usePlay((state) => state.logNames)
  return useMemo(() => {
    if (!told || viewer === null || parts === null) return ''
    const team = teams?.mode === 'two_headed_giant' ? teamOf(teams, viewer) : null
    return parts
      .happenedSince(news.log, news.after, {
        viewer,
        sharesLife: (seat) => seat === viewer || (team !== null && teamOf(teams, seat) === team),
        seat: name,
        card: (id) => objects[id]?.name || logNames[id] || 'a card',
        owner: (id) => objects[id]?.owner,
        controller: (id) => objects[id]?.controller,
      })
      .join(' ')
  }, [told, parts, news, teams, objects, logNames, viewer, name])
}

/** The words of a phone's note on the stack; all empty where there is none. */
export function useStackWords(): NoteWords {
  const noted = useStackNoted()
  const many = usePlay(seatCountOf) > 2
  const entries = useStackEntries()
  const objectsById = usePlay((state) => state.objectsById)
  const viewer = useViewerSeat()
  const name = useSeatNamer()
  // A phone on its side has the round in its strip, and the cost of it is no second note.
  const phone = useContext(HomeSlotsContext)?.phone === true
  const round = useRecap()
  const spent = useCost(noted)
  const cost = round.length === 0 ? spent : ''
  const parts = useParts()
  return useMemo(() => {
    const [top] = entries
    const controller = top === undefined ? undefined : objectsById[top.id]?.controller
    if (!noted || top === undefined || controller === undefined || parts === null)
      return noted && phone && round.length > 0
        ? { ...NO_WORDS, recap: round }
        : cost === ''
          ? NO_WORDS
          : { ...NO_WORDS, cost }
    const words = parts.stackWords(
      groupStack(
        entries.map((entry) => entry.id),
        objectsById,
      ),
      objectsById,
    )
    const aims = many ? ownedTargets(top, objectsById, viewer, name) : ''
    const who = controller === viewer ? 'You' : name(controller)
    const lead = !many || (words.says === '' && aims === '') ? '' : `${who}${aims === '' ? '' : ` → ${aims}`}`
    return { lead, ...words, cost, recap: [] }
  }, [noted, parts, many, entries, objectsById, viewer, name, cost, round, phone])
}

/**
 * What the ability on top of the stack does and what waits below it, in a phone's dock: its strip has the room for who
 * and at whom alone. It has one place while the seat is passed for and while it is asked, and a press opens the Stack
 * tab with all of it. The chips of the strip say the same to a screen reader. `beside`: next to the Stops button, in
 * the dock of a phone on its side.
 */
export function StackNote({ beside = false }: { beside?: boolean }) {
  const { lead, says, next, cost, recap } = useStackWords()
  const side = useContext(SideContext)
  const stack = says !== '' || next !== '' || lead !== ''
  if (!stack && cost === '' && recap.length === 0) return null
  return (
    <div
      data-slot="stack-note"
      aria-hidden="true"
      onClick={() => side?.activate(recap.length === 0 ? 'stack' : 'log')}
      className={cn(
        'flex min-w-0 cursor-pointer flex-col text-xs leading-[0.85rem] *:shrink-0',
        (cost !== '' || recap.length > 0) && 'overflow-hidden',
        // Upright it fills what the bar has between the line of the Stops button and the pass controls: four lines.
        // A clock on the question takes the lowest: what waits below gives way to how long is left.
        beside
          ? 'max-h-[3.4rem] flex-1 basis-32 self-start'
          : '-mb-1 h-[3.4rem] shrink-0 in-[.dock:has([data-slot=response-clock])]:h-[2.3rem] in-[.dock:has([data-slot=response-clock])]:*:data-[slot=note-next]:hidden',
      )}
    >
      {says === '' && lead === '' ? null : (
        <p
          title={[lead, says].filter((part) => part !== '').join(': ')}
          className={cn(next === '' || beside ? 'line-clamp-4' : 'line-clamp-3')}
        >
          {lead === '' ? null : (
            <span data-slot="note-lead" className="font-semibold">
              {lead}
              {says === '' ? '' : ': '}
            </span>
          )}
          {says === '' ? null : (
            <span data-slot="note-says">
              <SymbolText text={says} />
            </span>
          )}
        </p>
      )}
      {next === '' ? null : (
        // The lowest line is its own, however many lines the top item takes, so a pass does not move it.
        <p
          data-slot="note-next"
          title={next}
          className={cn('truncate text-muted-foreground', !beside && cost === '' && 'mt-auto')}
        >
          Then {next}
        </p>
      )}
      {recap.length === 0 ? null : (
        <RecapWords
          items={recap}
          className="line-clamp-4 leading-[0.85rem] in-[.dock:has([data-slot=response-clock])]:line-clamp-2"
        />
      )}
      {cost === '' ? null : (
        // Under the stack's words it has the lines they leave; what does not fit is cut off whole with the note's box.
        <p
          data-slot="note-cost"
          title={cost}
          className={cn(stack ? 'line-clamp-1 text-muted-foreground' : 'line-clamp-4')}
        >
          {cost}
        </p>
      )}
    </div>
  )
}
