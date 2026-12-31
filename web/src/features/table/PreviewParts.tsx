/** The pieces of the card preview's text: its sections, the state chips, the rules lines, a Room's doors and the face switch. */
import { Hand, Lock, LockOpen, Play } from 'lucide-react'
import type { ReactNode } from 'react'
import { anchor } from '@/features/learn/anchors'
import { cn } from '@/lib/utils'
import type { CardFaceView, ObjectView } from '@/protocol/generated'
import type { KeywordNote, RuleLine, StateFact } from './inspect'
import { unlockKey } from './prompt/activations'
import { doorWord } from './rooms'
import type { Doors } from './rooms'
import { AbilityLine, RulesText } from './RulesText'

/** The small heading over a group of the preview's lines; the list under it carries the same name for a screen reader. */
export function PreviewHeading({ children }: { children: string }) {
  return (
    <p aria-hidden="true" className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">
      {children}
    </p>
  )
}

/** One group of the preview under a hairline and its heading; it holds its lines apart from the group above. */
export function PreviewSection({
  title,
  slot,
  children,
}: {
  title?: string
  slot?: string
  children: ReactNode
}) {
  return (
    <div data-slot={slot} data-preview-section="" className="grid gap-1.5 border-t border-border pt-2.5">
      {title === undefined ? null : <PreviewHeading>{title}</PreviewHeading>}
      {children}
    </div>
  )
}

/** The tag after an ability the viewer can activate now. */
export function NowTag({ children = 'Can activate now' }: { children?: string }) {
  return (
    <span
      data-slot="preview-now"
      className="ml-1.5 inline-flex items-center gap-1 rounded-md bg-primary/15 px-1.5 py-0.5 align-middle text-xs font-medium text-foreground"
    >
      <Play aria-hidden="true" className="size-3 fill-current text-primary" />
      {children}
    </span>
  )
}

const FACT_TONE: Record<StateFact['tone'], string> = {
  plain: 'border-border bg-muted text-foreground',
  up: 'border-success bg-success/12 text-foreground',
  down: 'border-destructive bg-destructive/12 text-foreground',
  danger: 'border-destructive bg-destructive/12 text-foreground',
}

/** The state of the card as chips: each fact once, a moved number with what the card prints. */
export function StateChips({ facts }: { facts: readonly StateFact[] }) {
  if (facts.length === 0) return null
  return (
    <ul aria-label="State" data-slot="preview-state" className="flex flex-wrap gap-1.5">
      {facts.map((fact) => (
        <li
          key={fact.key}
          data-fact={fact.key}
          data-tone={fact.tone}
          className={cn(
            'inline-flex items-baseline gap-1.5 rounded-md border px-2 py-0.5 text-sm font-medium tabular-nums',
            FACT_TONE[fact.tone],
          )}
        >
          <span className="sr-only">{fact.words}</span>
          <span aria-hidden="true">{fact.text}</span>
          {fact.was === undefined ? null : (
            <span aria-hidden="true" className="text-xs font-normal text-muted-foreground">
              {fact.was}
            </span>
          )}
        </li>
      ))}
    </ul>
  )
}

/** One line of rules text: its words with symbols, its reminder in the quiet colour, and its marks. */
function RuleItem({ line }: { line: RuleLine }) {
  const hand = line.hand !== null
  return (
    <li
      data-now={line.now || undefined}
      data-hand={hand || undefined}
      className={cn(
        'border-s-2 ps-2',
        line.now ? 'border-primary' : hand ? 'border-support-manual' : 'border-transparent',
        hand ? 'rounded-e-md bg-support-manual/12 py-1 pe-1.5' : null,
      )}
    >
      <AbilityLine text={line.text} keyword={line.keyword} />
      {line.reminder === null ? null : (
        <span data-slot="preview-reminder" className="text-muted-foreground italic">
          {' ('}
          <RulesText text={line.reminder} />
          {')'}
        </span>
      )}
      {line.now ? <NowTag /> : null}
      {line.hand === null ? null : (
        <span data-slot="preview-line-hand" className="mt-0.5 flex items-start gap-1 text-xs">
          <Hand aria-hidden="true" className="mt-0.5 size-3 shrink-0 text-support-manual" />
          <span>
            <span className="font-semibold">You do this by hand.</span> {line.hand.reason}
          </span>
        </span>
      )}
    </li>
  )
}

/** The rules text line by line, selectable; the ones offered now carry an edge and "Can activate now". */
export function RuleLines({ label, lines }: { label: string; lines: readonly RuleLine[] }) {
  return (
    <ul aria-label={label} data-slot="preview-rules" className="grid gap-1.5 leading-snug select-text">
      {lines.map((line) => (
        <RuleItem key={line.key} line={line} />
      ))}
    </ul>
  )
}

/** The doors of a Room with their state, the mark of one the viewer can unlock now, and each half's rules text. */
export function DoorList({
  object,
  doors,
  faces,
  usable,
}: {
  object: ObjectView
  doors: Doors
  faces: readonly CardFaceView[]
  usable: readonly string[]
}) {
  return (
    <ul aria-label="Doors" data-slot="preview-doors" className="grid gap-2">
      {doors.map((door, at) => (
        <li key={at} data-door={at} data-unlocked={door.unlocked} className="grid gap-0.5">
          <p className="inline-flex items-center gap-1 font-semibold">
            {door.unlocked ? (
              <LockOpen aria-hidden="true" className="size-3.5 shrink-0 text-success" />
            ) : (
              <Lock aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />
            )}
            <span>{doorWord(door)}</span>
          </p>
          {/* Its own line: the door's state reads alone and the mark is announced apart from it. */}
          {usable.includes(unlockKey({ card: object.id, face: at, name: door.name, land: false })) ? (
            <p data-slot="preview-unlock-now">
              <NowTag>Can unlock now</NowTag>
            </p>
          ) : null}
          {(faces[at]?.oracle_text ?? '') === '' ? null : (
            <p data-slot="preview-oracle" className="leading-snug whitespace-pre-line select-text">
              <RulesText text={faces[at]?.oracle_text ?? ''} />
            </p>
          )}
        </li>
      ))}
    </ul>
  )
}

/** The faces of a card of several as a switch: the one shown is pressed, the one in play is named so. */
export function FaceSwitch({
  faces,
  own,
  shown,
  onShow,
}: {
  faces: readonly CardFaceView[]
  own: number
  shown: number
  onShow: (face: number) => void
}) {
  return (
    <div
      role="group"
      aria-label="Faces"
      data-slot="preview-faces"
      className="flex w-full gap-0.5 rounded-lg bg-muted p-0.5"
    >
      {faces.map((face, at) => (
        <button
          key={at}
          type="button"
          aria-pressed={at === shown}
          aria-label={at === shown ? `${face.name}, shown` : `Show ${face.name}`}
          onClick={() => onShow(at)}
          className={cn(
            'relative hit-area grid min-w-0 flex-1 rounded-md px-2 py-1 text-left text-xs leading-tight font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring',
            at === shown
              ? 'bg-popover text-foreground shadow-sm ring-1 ring-foreground/15'
              : 'text-muted-foreground hover:text-foreground',
          )}
        >
          <span className="truncate">{face.name}</span>
          <span className="font-normal text-muted-foreground">
            {at === own ? 'In use' : at === 0 ? 'Front' : 'Other face'}
          </span>
        </button>
      ))}
    </div>
  )
}

/** The keywords of the card and the rules words it uses, each with its reminder. */
export function KeywordNotes({ notes }: { notes: readonly KeywordNote[] }) {
  if (notes.length === 0) return null
  return (
    <PreviewSection title="Keywords" slot="preview-keywords">
      <ul
        aria-label="Keyword reminders"
        data-slot="preview-reminders"
        {...anchor('preview.keywords')}
        className="grid gap-1 leading-snug"
      >
        {notes.map((note) => (
          <li key={note.title}>
            <span className="font-semibold">{note.title}</span>
            {note.text === null ? null : <span className="text-muted-foreground">: {note.text}</span>}
          </li>
        ))}
      </ul>
    </PreviewSection>
  )
}
