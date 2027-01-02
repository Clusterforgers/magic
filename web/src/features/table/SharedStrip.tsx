import { memo, useContext, useRef } from 'react'
import { useDebouncedValue } from '@/hooks/useDebouncedValue'
import { anchor } from '@/features/learn/anchors'
import { usePlay } from '@/features/game/gameContext'
import { useAfterDelay } from '@/hooks/useAfterDelay'
import { cn } from '@/lib/utils'
import { CombatLegend } from './combat/CombatLegend'
import { useSeatNamer } from './names'
import { OpeningStatus } from './OpeningStatus'
import { TeamConsult } from './TeamConsult'
import { AwayMark } from './PodParts'
import { awaySeats, awayText, untimed } from './presenceText'
import { NothingToDoBanner } from './prompt/NothingToDoBanner'
import { HomeSlotsContext } from './prompt/useDecisionHome'
import { ownDecision } from './prompt/ownDecision'
import { bannerInputOf, isYourTurn } from './selectors'
import { StackChips } from './StackChips'
import { useUnderDock } from './stripRoom'
import { RecapWords, useRecap } from './RecapWords'
import { TurnTicker } from './turn/TurnTicker'
import { useIsReplay } from './tableOptions'
import { passingShort, passingText, usePassing } from './passingText'
import { priorityText, replayLine, waitingOn, waitingText } from './turnText'
import { useStable } from './useStable'

/** The note that this seat has nothing to do or that a play was taken back; drawn only while it says something. */
function NothingToDoNote({ prompt }: { prompt: boolean }) {
  return (
    <div
      // On one line the note keeps its few words whole and the stack chips give way to it. A phone's line is the
      // stack's and the waiting line's, but for a play taken back, which is said there in one truncated line (the
      // whole sentence in its title and for a reader).
      className="hidden shrink-0 has-data-[slot=nothing-to-do]:block has-data-[slot=rewound]:block max-sm:min-w-0 max-sm:shrink max-sm:[&:not(:has([data-slot=rewound]))]:hidden! max-sm:[&_[data-slot=nothing-to-do]]:hidden max-sm:[&_[data-slot=rewound]]:max-w-full max-sm:[&_[data-slot=rewound]]:truncate [&_[data-slot=nothing-to-do-region]]:basis-auto"
    >
      <NothingToDoBanner beside={prompt} />
    </div>
  )
}

/** How long a sent answer may wait for the server's next word before the strip says it is working (Doherty). */
export const WORKING_AFTER_MS = 400

/**
 * A quiet working mark: drawn once an answer this seat sent has waited `WORKING_AFTER_MS` for the server, gone with the
 * server's next word. A small turning ring; under reduced motion a still one.
 */
function WorkingMark() {
  const waiting = usePlay((state) => state.answered !== null)
  const shown = useAfterDelay(waiting, WORKING_AFTER_MS)
  if (!shown) return null
  return (
    <span
      data-slot="working-mark"
      role="status"
      title="Sent; waiting for the server"
      className="ms-2 inline-flex size-4 shrink-0 items-center justify-center motion-safe:animate-in motion-safe:fade-in motion-safe:duration-base"
    >
      <span
        aria-hidden="true"
        className="size-3 rounded-full border-2 border-muted-foreground/40 border-t-muted-foreground motion-safe:animate-spin"
      />
      <span className="sr-only">Sent, waiting for the server</span>
    </span>
  )
}

/**
 * Beside a note the priority line waits for a strip that holds the top spell's name too: the note and the spell say more.
 */
const ROOMY = 'sm:@max-[60rem]/strip:in-[[data-slot=strip-status]:has([data-slot=nothing-to-do])]:hidden'

/** Beside what an ability does, the waiting line and the pods say who has priority: the words of the ability take the room. */
const SAID = 'in-[[data-slot=strip-row]:has([data-slot=chip-says])]:sr-only'

/** On a phone on its side, whose dock has those words, whose the top item is and at whose card it aims takes the room. */
const SAID_SMALL = 'in-[[data-slot=strip-row]:has([data-slot=stack-chips])]:sr-only'

/**
 * Between an answer and the next question nobody is waited for: beside the recap those words would only take its room for
 * a moment, and it would wrap to two lines and back.
 */
const BETWEEN = 'in-[[data-slot=strip-row]:has([data-slot=recap])]:sr-only'

/** A wait is read aloud once it has stood this long, in ms. */
export const SAID_AFTER_MS = 1500

/** Who has priority over the key to the combat lines: two short lines, together the height of a stack chip. */
function StripMeta({
  holder,
  small,
  between,
  className,
}: {
  holder: string
  small: boolean
  between: boolean
  className?: string
}) {
  return (
    <div
      data-slot="strip-meta"
      className={cn(
        '@max-[42rem]/strip:in-[[data-slot=strip-status]:has([data-slot=nothing-to-do])]:[&_[data-slot=combat-key]]:hidden',
        '@max-[64rem]/strip:in-[[data-slot=strip-row]:has([data-slot=chip-says])]:[&_[data-slot=combat-key]]:hidden',
        'flex shrink-0 flex-col justify-center whitespace-nowrap text-xs leading-4 empty:hidden [&_[data-slot=combat-key]]:flex-nowrap [&_[data-slot=combat-key]]:gap-x-3',
        className,
      )}
    >
      {holder === '' ? null : (
        <p
          data-slot="priority"
          title={holder}
          className={cn(
            'text-muted-foreground max-sm:sr-only',
            ROOMY,
            small ? SAID_SMALL : SAID,
            between && BETWEEN,
          )}
        >
          {holder}
        </p>
      )}
      <CombatLegend />
    </div>
  )
}

/** What the others' turns held, in the room the empty stack leaves; the dock of a phone held upright has it instead. */
function StripRecap({ small }: { small: boolean }) {
  const items = useRecap()
  return items.length === 0 ? null : (
    <RecapWords
      items={items}
      className={cn('line-clamp-2 flex-1', small ? 'leading-[0.85rem]' : 'leading-4')}
    />
  )
}

/**
 * The shared strip between the opponents and your board: one status line of fixed height in every prompt and between
 * prompts. The spells on the stack as chips, then the status (who has priority, what the game waits for, the notes
 * and the opening hands) and the ticker of the last batch. It asks nothing: a decision is answered
 * in its home (`prompt/home.ts`), never here.
 */
export const SharedStrip = memo(function SharedStrip({ inset = 0 }: { inset?: number }) {
  const name = useSeatNamer()
  const { small = false, phone = false } = useContext(HomeSlotsContext) ?? {}
  const stage = usePlay((state) => state.view?.stage ?? 'PreGame')
  const priority = usePlay((state) => state.view?.priority ?? null)
  const replay = useIsReplay()
  const waiting = usePlay(useStable(waitingOn))
  // A replay waits for nobody: its line says whose turn and step it is at this step, as the turn badge does.
  const line = usePlay((state) => (replay ? replayLine(bannerInputOf(state), name) : null))
  const away = usePlay(useStable((state) => (replay ? [] : awaySeats(state, waitingOn(state)))))
  const mine = usePlay((state) => ownDecision(state) !== null)
  const yourTurn = usePlay(isYourTurn)
  // Who holds priority says something only while the game waits for a pass. A question to one seat, an attack or a
  // block stands before any priority, and "Di has priority" beside it names the wrong player.
  const passes = waiting.kind !== 'others' || waiting.what === undefined || waiting.what === 'Priority'
  const holder = priority !== null && passes && !mine ? priorityText(priority, stage, name) : ''
  // The server passes for this seat while it holds priority: "You have priority" would send it looking for a button.
  const passing = usePassing()
  const passed = usePlay(passingText)
  const status = line ?? (passing ? passed : waitingText(waiting, name))
  // What a phone's line says of it: who, not what they decide, so that what just happened has room beside it.
  const lead =
    line === null && waiting.kind === 'others' && !passing
      ? waitingText({ kind: 'others', seats: waiting.seats }, name)
      : (status.split(' · ')[0] ?? '')
  const rest = status.slice(lead.length)
  const short = passing ? passingShort(lead) : lead
  // The seconds somebody is away tick to the eye alone: a reader hears once who it is.
  const said = useDebouncedValue(
    mine ? '' : [status, ...(away.length === 0 ? [] : [awayText(untimed(away), name)])].join(' · '),
    SAID_AFTER_MS,
  )
  const answered = usePlay((state) => state.answered !== null)
  const between = waiting.kind === 'idle' && (answered || !passing)
  const sheet = useRef<HTMLDivElement>(null)
  const underDock = useUnderDock(sheet)
  return (
    <section
      aria-label="Turn and priority"
      data-region="shared"
      {...anchor('shared')}
      data-your-turn={yourTurn || undefined}
      // Only the sheet takes presses: the corner beside it is the pod column's.
      className="pointer-events-none relative z-20 min-h-0 max-sm:[&_[data-slot=combat-key]]:hidden"
    >
      <div
        ref={sheet}
        data-slot="shared-sheet"
        data-fx-anchor="stack"
        data-your-turn={yourTurn || undefined}
        // The strip starts beside the pod column, which keeps the life of the seat above it in view.
        // What a question grown over the strip would cover ends before it.
        style={{
          ...(inset === 0 ? {} : { left: inset }),
          ...(underDock === 0 ? {} : { paddingRight: underDock }),
        }}
        // The edge takes the colour of the phase; on your turn the gold glow of `your-turn-cue` lies outside it.
        data-phase-tokens=""
        data-themed=""
        className={cn(
          '@container/strip strip-room pointer-events-auto absolute inset-0 flex items-center overflow-hidden pointer-coarse:overflow-x-clip pointer-coarse:overflow-y-visible plaque rounded-xl border-2 border-phase px-3 max-sm:px-2',
          yourTurn && 'your-turn-cue',
        )}
      >
        <div data-slot="strip-row" className="flex min-w-0 flex-1 items-center gap-x-3 self-stretch">
          <div
            data-slot="strip-stack"
            // A stack that can fold keeps room for the top chip and "+N more" ("+N" on a phone) whole, folded or not, so
            // folding never changes the room the chips are measured in; the status line truncates first.
            className="flex min-w-0 shrink-[4] items-center overflow-hidden pointer-coarse:overflow-x-clip pointer-coarse:overflow-y-visible flex-1 in-[[data-slot=strip-row]:has([data-slot=opening-status])]:flex-none has-data-[can-fold]:min-w-28 sm:has-data-[slot=stack-chips]:min-w-64 sm:has-data-[can-fold]:min-w-64 sm:@min-[50rem]/strip:has-data-[can-fold]:min-w-96 sm:has-data-[slot=chip-says]:min-w-[min(26rem,60%)] max-sm:[&_[data-slot=stack-more-word]]:sr-only"
          >
            <StackChips />
            {phone ? null : <StripRecap small={small} />}
          </div>
          <div
            data-slot="strip-status"
            // What does not fit beside the status wraps under the strut, which is as high as the strip: a part of this
            // line stands whole or not at all. In a strip cut short by the dock the stack keeps all the room.
            // Over a stack a wide strip keeps the room of the longest usual line, so a pass to another name moves no chip.
            className="@min-[50rem]/strip:in-[[data-slot=strip-row]:has([data-slot=stack-chips])]:min-w-72 sm:@max-[24rem]/strip:in-[[data-slot=strip-row]:has([data-slot=stack-chips])]:hidden flex min-w-0 flex-wrap self-stretch overflow-hidden before:-me-3 before:h-full before:w-0 sm:has-data-[slot=opening-status]:flex-1 items-center gap-x-3 whitespace-nowrap"
          >
            {/* A pass takes the priority round the table in a second: only a wait that lasts is read aloud. */}
            <p data-slot="waiting-said" aria-live="polite" aria-atomic="true" className="sr-only">
              {mine ? '' : said}
            </p>
            {mine ? null : (
              <p
                data-slot="waiting-line"
                aria-hidden="true"
                title={status}
                // The note that explains why nothing is asked says more than that this seat is passed for, so it stands first.
                className={cn(
                  'max-w-full min-w-0 shrink truncate text-sm font-medium',
                  passing && 'order-1',
                  passing && ROOMY,
                  // On a phone the dock says it beside the Stops button (`PassingNote`), so the strip keeps its room.
                  passing && 'max-sm:sr-only',
                  between && BETWEEN,
                  // The line of the opening hands names who still decides.
                  small && 'in-[[data-slot=strip-status]:has([data-slot=opening-status])]:sr-only',
                  // Over a stack a phone's line is that of the top item, whose and at whom; its dock says whom the game waits for.
                  'max-sm:in-[[data-slot=strip-row]:has([data-slot=stack-chips])]:sr-only',
                )}
              >
                {/* A phone's line leaves its room to the top spell: how many have passed is on the pods. */}
                {short === lead ? (
                  lead
                ) : (
                  <>
                    <span className="@max-[40rem]/strip:hidden">{lead}</span>
                    <span className="@min-[40rem]/strip:hidden">{short}</span>
                  </>
                )}
                {rest === '' ? null : <span className="max-sm:sr-only">{rest}</span>}
                {away.length === 0 ? null : (
                  <span data-slot="away-note" className="max-sm:sr-only">
                    {' · '}
                    <AwayMark className="mr-1" />
                    {/* A phone says it on the pod alone. */}
                    {awayText(away, name)}
                  </span>
                )}
              </p>
            )}
            {mine ? null : <WorkingMark />}
            {/* A phone's strip is short: the note has its few words there too, and the stack the room. */}
            <NothingToDoNote prompt={mine || small} />
            {/* A phone's bar says who is still deciding beside Keep and Mulligan. */}
            <div className="contents max-sm:hidden">
              <OpeningStatus />
            </div>
            <StripMeta
              holder={passing ? '' : holder}
              small={small}
              between={between}
              className="ms-auto shrink-0 items-end"
            />
          </div>
          <div
            // A phone's strip has room for one of the two: beside a spell on the stack the ticker only says it again.
            // An ability that says what it does needs the room at every size.
            // Over a stack a wide strip keeps its place while it is silent, so its words push no chip aside: from the width
            // that holds it beside the status and the least room of a folded stack.
            className={cn(
              '@min-[56.75rem]/strip:in-[[data-slot=strip-row]:has([data-slot=stack-chips])]:min-w-53',
              'max-w-[40%] min-w-0 shrink-0 in-[[data-slot=strip-row]:has([data-slot=recap])]:hidden in-[[data-slot=strip-row]:has([data-slot=chip-says])]:hidden max-sm:max-w-[65%]',
              small && 'in-[[data-slot=strip-row]:has([data-slot=strip-stack]>*)]:hidden',
            )}
          >
            <TurnTicker />
          </div>
        </div>
      </div>
      {/* The strip is lower than a button: it hangs under it, on your empty board beside that board's own words. */}
      <div
        data-slot="consult-slot"
        style={inset === 0 ? undefined : { left: inset }}
        className="pointer-events-auto absolute top-full mt-1.5 empty:hidden max-sm:right-1 sm:ms-44"
      >
        <TeamConsult hung />
      </div>
    </section>
  )
})
