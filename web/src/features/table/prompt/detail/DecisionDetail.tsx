import { useContext } from 'react'
import type { ReactNode } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectView, RunEntryView, RunView } from '@/protocol/generated'
import { CardFace } from '../../CardFace'
import { RulesText } from '../../RulesText'
import { SideContext } from '../../sideContext'
import { usePreviewHandlers } from '../../usePreviewHandlers'
import { useOracleText } from '../oracleWords'
import { ownDecision } from '../ownDecision'
import { ArtDisc, ASK_CARD } from './AskerChip'
import { shownWords, askKicker, kindKey, markedPieces, runRowWords } from './asking'
import type { Asker } from './asking'
import { lightHandlers } from './boardBadges'
import { useMarkedClauses } from './openClauses'
import { outcomeOf } from './runMemory'
import { HomeSlotsContext } from '../useDecisionHome'
import { useAsker } from './useAsker'
import type { ShownAsker } from './useAsker'

/** A kicker line: its lead in the accent, the rest after a dot. */
export function Kicker({ lead, rest }: { lead: string; rest?: string }) {
  return (
    <p data-slot="detail-kicker" className="detail-kicker">
      <b>{lead}</b>
      {rest === undefined || rest === '' ? null : ` · ${rest}`}
    </p>
  )
}

/** Rules text with the asked clause marked, and those asked with it in one question (`also`) as long as they are open. */
export function MarkedRules({
  text,
  clause,
  also,
}: {
  text: string
  clause: readonly [number, number] | undefined
  also?: Asker['also']
}) {
  const pieces = markedPieces(text, useMarkedClauses(clause, also))
  return (
    <p
      data-slot="detail-rules"
      // A modal text keeps its bullet lines.
      className="text-[0.8125rem] leading-[1.1875rem] whitespace-pre-line text-muted-foreground"
    >
      {pieces.map((piece, at) =>
        piece.marked ? (
          <mark key={at} data-slot="asked-clause" className="detail-clause">
            <RulesText text={piece.text} />
          </mark>
        ) : (
          <RulesText key={at} text={piece.text} />
        ),
      )}
    </p>
  )
}

/** The words of the asking card and its asked clause (`shownWords`), the card's own text read where the server sent none. */
function useAskedText(
  asker: ShownAsker,
): { text: string; clause: readonly [number, number] | undefined } | null {
  const question = usePlay((state) => {
    const kind = ownDecision(state)?.decision.kind
    return kind !== undefined && 'YesNo' in kind ? (kind.YesNo.text ?? '') : null
  })
  // The card's own text is read only where the server sent none (a spell).
  const own = useOracleText(asker.text === undefined ? asker.object : undefined)
  return shownWords(asker, own, question)
}

/** The asking card as a card frame with its tag, name and rules text. */
function AskEntry({ asker, tag }: { asker: ShownAsker; tag: string }) {
  const words = useAskedText(asker)
  const preview = usePreviewHandlers(asker.object?.id ?? -1, undefined, undefined, asker.unheld)
  // The picture is read as any card is; the text beside it holds words that open on a press of their own.
  const { onFocus: _f, onBlur: _b, onPointerEnter: _in, onPointerLeave: _out, ...look } = preview
  const light = lightHandlers(asker.board)
  return (
    <div
      data-slot="ask-entry"
      {...ASK_CARD}
      data-asker={asker.board ?? asker.object?.id}
      className="detail-entry"
      onPointerEnter={(event) => {
        light.onPointerEnter?.()
        if (asker.object !== undefined) preview.onPointerEnter(event)
      }}
      onPointerLeave={() => {
        light.onPointerLeave?.()
        preview.onPointerLeave()
      }}
    >
      <span
        aria-hidden="true"
        data-slot="ask-card"
        {...(asker.object === undefined ? {} : look)}
        className="relative grid h-(--card-h) w-(--card-w) shrink-0 place-items-center rounded-lg shadow-e2 [--card-h:8rem] [--card-w:5.75rem] in-data-[where=sheet]:[--card-h:5.75rem] in-data-[where=sheet]:[--card-w:4.125rem]"
      >
        {asker.object === undefined ? (
          <span className="grid size-full place-items-center rounded-md border-2 border-border-strong bg-muted text-xs text-muted-foreground">
            Card
          </span>
        ) : (
          <CardFace object={asker.object} role={null} size="normal" fit upright />
        )}
      </span>
      <div className="grid min-w-0 content-start gap-1.5">
        <span data-slot="ask-tag" className="detail-tag">
          {tag}
        </span>
        <b className="text-sm leading-[1.125rem] font-semibold">
          {asker.shown === '' ? 'A card' : asker.shown}
        </b>
        {words === null ? null : <MarkedRules text={words.text} clause={words.clause} also={asker.also} />}
      </div>
    </div>
  )
}

/**
 * A done or waiting trigger of the run: its number or tick, its picture, its name and what it did or does. Equal ones
 * after each other are one row with their count.
 */
function RunRow({
  entry,
  count,
  place,
  index,
  outcome,
}: {
  entry: RunEntryView
  count: number
  place: number
  index: number
  outcome: string | undefined
}) {
  const object = usePlay((state): ObjectView | undefined =>
    entry.source === undefined ? undefined : state.objectsById[entry.source],
  )
  const done = place < index - 1
  const name = entry.name ?? object?.name ?? 'A trigger'
  return (
    <li
      data-slot="run-row"
      data-plain=""
      data-done={done || undefined}
      className="detail-row"
      {...lightHandlers(object?.id)}
    >
      <span className="detail-number" data-tone={done ? 'done' : undefined}>
        {done ? '✓' : place + 1}
      </span>
      <ArtDisc object={object} name={name} className="size-8 rounded-md" />
      <span className="grid min-w-0">
        <span className="flex min-w-0 gap-1 text-[0.8125rem] leading-[1.125rem] font-semibold">
          <span className="truncate">{name}</span>
          {count > 1 ? <span className="shrink-0 tabular-nums">×{count}</span> : null}
        </span>
        <span
          // Two lines that wrap: nothing in the column is cut sideways.
          className={cn('line-clamp-2 text-xs leading-4', done ? 'text-success' : 'text-muted-foreground')}
          title={runRowWords(entry, place, index, outcome)}
        >
          <RulesText text={runRowWords(entry, place, index, outcome)} />
        </span>
      </span>
      <span />
    </li>
  )
}

/** What asks: the kicker, then the asking card with its place when it is one of several triggers. */
function Asking({ asker }: { asker: ShownAsker }) {
  const { lead, rest } = askKicker(asker)
  const run = asker.run
  return (
    <>
      <Kicker lead={lead} rest={rest} />
      <AskEntry
        asker={asker}
        tag={run === undefined ? 'Asking you' : `Asking · ${run.index} of ${run.entries.length}`}
      />
    </>
  )
}

/**
 * The other triggers of the run, done and waiting, under the question: however many there are, the question and its
 * answers keep their place right under the asking card.
 */
function RunRest({ run }: { run: RunView }) {
  const rows: { entry: RunEntryView; place: number; count: number; words: string }[] = []
  for (const [place, entry] of run.entries.entries()) {
    if (place === run.index - 1) continue
    const done = place < run.index - 1
    const outcome = outcomeOf(run.id, place + 1)
    const words = JSON.stringify([entry.name, done, done ? outcome : entry.text])
    const last = rows.at(-1)
    if (last !== undefined && last.words === words) last.count += 1
    else rows.push({ entry, place, count: 1, words })
  }
  return (
    <ol
      data-slot="run"
      aria-label={`Your other triggers, ${run.index} of ${run.entries.length} asks now`}
      className="grid list-none gap-1.5"
    >
      {rows.map(({ entry, place, count }) => (
        <RunRow
          key={place}
          entry={entry}
          count={count}
          place={place}
          index={run.index}
          outcome={outcomeOf(run.id, place + 1)}
        />
      ))}
    </ol>
  )
}

/** The decisions whose own choices open the detail, so the asking card is not drawn above them. */
const OWN_HEAD: ReadonlySet<string> = new Set(['PayMana'])

/**
 * The detail of the decision this seat must answer, for the Stack column and the sheet over the hand: the asking card
 * with its rules text and the asked clause, under it the element the prompt draws what it chooses among into
 * (`PromptLayout` portals its choices here), and then the other triggers of its run. `where` sizes the card.
 */
export function DecisionDetail({ where, children }: { where: 'column' | 'sheet'; children?: ReactNode }) {
  const side = useContext(SideContext)
  const homes = useContext(HomeSlotsContext)
  const asker = useAsker()
  const kind = usePlay((state) => {
    const own = ownDecision(state)
    return own === null ? '' : kindKey(own.decision.kind)
  })
  return (
    <section
      data-slot="decision-detail"
      data-where={where}
      aria-label="Your decision"
      className="grid min-w-0 content-start gap-2"
    >
      {asker === null || OWN_HEAD.has(kind) ? null : <Asking asker={asker} />}
      {where === 'column' ? (
        // The question, its reading, the detail, the clock and the answers (`PromptLayout` draws them here).
        <div ref={homes?.setPanel} data-slot="decision-panel" className="min-w-0 empty:hidden" />
      ) : (
        <div
          ref={side?.setDetail}
          data-slot="decision-choices"
          data-decision={kind}
          className="grid min-w-0 content-start gap-2 empty:hidden"
        />
      )}
      {asker?.run === undefined || OWN_HEAD.has(kind) ? null : <RunRest run={asker.run} />}
      {children}
    </section>
  )
}
