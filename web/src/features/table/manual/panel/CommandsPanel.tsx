import { anchor } from '@/features/learn/anchors'
import { lazy, Suspense, useEffect, useId, useRef, useState } from 'react'
import type { KeyboardEvent } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { CounterKind, ManaType, ObjectId, PlayerId, TokenOfferView } from '@/protocol/generated'
import { useSeatNamer } from '../../names'
import { identityOf } from '../../commander'
import { playerOf } from '../../selectors'
import { clockKind } from '../../prompt/clockText'
import { ownDecision } from '../../prompt/ownDecision'
import { ResponseClock } from '../../prompt/ResponseClock'
import { lazyPart } from '../../lazyPart'
import { GAME_OVER, MANA_KINDS, OUT_OF_GAME } from '../offers'
import { AmountField } from './AmountField'
import { pendingLook } from './arrange'
import { CardGroup } from './CardGroup'
import { DueGroup } from './DueGroup'
import { FeedbackLine } from './FeedbackLine'
import { useManualSender } from './feedback'
import { panelGroups, previewOf, startDraft, subjectOf } from './commands'
import { COMMAND_ICONS } from './icons'
import { LifeCounter } from './LifeCounter'
import { RollChoice } from './RollChoice'
import { RowButton } from './RowButton'

import { useRevealOnOpen } from './reveal'
import type { Command, CommandId, PanelDraft, PanelGroup, PanelInput, PanelSeat } from './commands'

// The bodies of looking at the top cards and of a search are rare, so they load apart from the table, as the panel opens.
const loadLook = () => import('./LookTopBody')
const loadTutor = () => import('./TutorBody')
const LookTopBody = lazy(() => loadLook().then((module) => ({ default: module.LookTopBody })))
const TutorBody = lazy(() => loadTutor().then((module) => ({ default: module.TutorBody })))
const TOKEN = lazyPart(() => import('./TokenChoice').then((module) => module.TokenChoice))

/** Loads the code of the token chooser; the panel calls it as it mounts, so the Tokens row opens whole. */
export const preloadTokenChoice = TOKEN.load

const NO_COUNTERS: readonly (readonly [CounterKind, number])[] = []
const NO_CARDS: readonly ObjectId[] = []
const NO_TOKENS: readonly TokenOfferView[] = []

/** The commands no other command takes back (the library's order is lost), and what their row says about it. */
const LASTING: ReadonlySet<CommandId> = new Set<CommandId>(['mill', 'exileTop', 'bottomTop', 'shuffle'])
const LASTING_WORDS = 'This cannot be undone: the library’s order is lost.'

/** The Life row sits under the open life counter and adds what the counter's buttons lack: any amount, with a preview. */
const MORE_LIFE = { label: 'More life options', effect: 'Any amount, with a preview of the change.' }

/** The cards the seat looked at by hand and has not put back: its known top cards while its last look of `kind` is still open. */
function lookedOf(
  known: readonly ObjectId[] | undefined,
  log: Parameters<typeof pendingLook>[0],
  seat: number,
  kind: 'look' | 'search',
): readonly ObjectId[] {
  if (known === undefined || known.length === 0) return NO_CARDS
  return pendingLook(log, seat) === kind ? known : NO_CARDS
}

/**
 * What the seat's commands are made from, or null for a viewer that is no seat of the game. `pick` is the other seat
 * whose life, counters and library top the commands change; a seat that left the game is not picked.
 */
function usePanelInput(pick: PlayerId | null): PanelInput | null {
  const nameOf = useSeatNamer()
  const players = usePlay((state) => state.view?.players)
  const mine = usePlay(
    useShallow((state) => {
      const player = state.seat === null ? undefined : playerOf(state, state.seat)
      if (state.seat === null || player === undefined) return null
      return {
        seat: state.seat,
        life: player.life,
        library: player.library.count,
        hand: player.hand.count,
        counters: player.counters ?? NO_COUNTERS,
        looked: lookedOf(player.known_top, state.log, state.seat, 'look'),
        searched: lookedOf(player.known_top, state.log, state.seat, 'search'),
        off: state.result !== null ? GAME_OVER : player.lost !== null ? OUT_OF_GAME : undefined,
      }
    }),
  )
  // An array of strings, which `useShallow` keeps the same while the colours do not change.
  const identity = usePlay(
    useShallow((state) => {
      const player = state.seat === null ? undefined : playerOf(state, state.seat)
      return player === undefined ? null : identityOf(player, state.objectsById)
    }),
  )
  const tokens = usePlay((state) => state.view?.tokens ?? NO_TOKENS)
  if (mine === null) return null
  const seats = (players ?? [])
    .filter((player) => player.lost === null)
    .map((player): PanelSeat => ({
      seat: player.seat,
      name: nameOf(player.seat),
      life: player.life,
      library: player.library.count,
      counters: player.counters ?? NO_COUNTERS,
    }))
    .sort((a, b) => Number(b.seat === mine.seat) - Number(a.seat === mine.seat) || a.seat - b.seat)
  const subject = pick === null || pick === mine.seat ? undefined : seats.find((each) => each.seat === pick)
  return {
    ...mine,
    name: nameOf(mine.seat),
    tokens,
    seats,
    ...(subject === undefined ? {} : { subject }),
    ...(identity === null ? {} : { identity }),
  }
}

/** Who the commands that change a seat's numbers (life, counters, Mill, Exile from the top) act on. */
function SubjectPicker({ input, onPick }: { input: PanelInput; onPick: (seat: PlayerId | null) => void }) {
  const id = useId()
  const seats = input.seats ?? []
  if (seats.length < 2) return null
  return (
    <div data-slot="commands-subject" className="grid gap-1 px-2 pt-1">
      <label htmlFor={id} className="text-xs font-medium text-muted-foreground">
        Life, counters, Mill and Exile from the top change
      </label>
      <NativeSelect
        id={id}
        value={String(input.subject?.seat ?? input.seat)}
        onChange={(event) => {
          const picked = Number(event.currentTarget.value)
          onPick(picked === input.seat ? null : picked)
        }}
      >
        {seats.map((each) => (
          <NativeSelectOption key={each.seat} value={String(each.seat)}>
            {each.seat === input.seat ? `You (${each.name})` : each.name}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </div>
  )
}

/**
 * The response clock of the seat's pending decision, kept at the top of the panel while it scrolls: a seat working
 * here may have the prompt strip out of sight (a sheet on a phone), and the server answers for it at zero. It is the
 * prompt's own `ResponseClock`, silent because the prompt announces the start; without a clock it draws nothing, not even its box.
 */
function PanelClock() {
  const pending = usePlay(ownDecision)
  const running = usePlay((state) => {
    const own = ownDecision(state)
    return own !== null && state.clock?.id === own.id
  })
  if (pending === null || !running) return null
  return (
    <div data-slot="commands-clock" className="sticky top-0 z-10 rounded-md bg-muted px-3 py-1.5">
      <ResponseClock id={pending.id} kind={clockKind(pending.decision.kind)} quiet />
    </div>
  )
}

/**
 * The Commands panel: what the seat does by hand, opened by the lines due by hand (`DueGroup`) and grouped as You,
 * Library and Make, each command a row that opens in place with its amount, the change it will make and one Apply button. Nothing is sent before Apply. A viewer that is
 * no seat of the game has no panel.
 */
export function CommandsPanel({ initialOpen = null }: { initialOpen?: CommandId | null }) {
  const [pick, setPick] = useState<PlayerId | null>(null)
  const input = usePanelInput(pick)
  // One row is open at a time, whichever group it is in; a command of the picked card is `card:` and its id.
  const [open, setOpen] = useState<string | null>(initialOpen)
  useEffect(() => {
    void loadLook()
    void loadTutor()
    void TOKEN.load()
  }, [])
  if (input === null) return null
  const groups = panelGroups(input)
  return (
    <section
      aria-label="Commands"
      data-slot="commands-panel"
      {...anchor('commands')}
      className="grid h-full min-h-0 content-start gap-1 overflow-y-auto overscroll-contain pr-1"
    >
      <PanelClock />
      <DueGroup />
      {input.off === undefined ? null : (
        <p data-slot="commands-off" className="px-2 text-xs text-muted-foreground">
          {input.off}
        </p>
      )}
      <SubjectPicker input={input} onPick={setPick} />
      {groups.map((group) => (
        <Group key={group.id} group={group} input={input} open={open} setOpen={setOpen} />
      ))}
      <CardGroup open={open} setOpen={setOpen} />
    </section>
  )
}

interface GroupProps {
  group: PanelGroup
  input: PanelInput
  open: string | null
  setOpen: (id: string | null) => void
}

function Group({ group, input, open, setOpen }: GroupProps) {
  const heading = useId()
  return (
    <div role="group" aria-labelledby={heading} data-group={group.id} className="grid gap-0.5 py-1">
      <h3 id={heading} className="px-2 pt-1 text-xs font-medium text-muted-foreground">
        {group.label}
      </h3>
      {/* Keyed by the seat so a run of taps still pending is sent to the seat it was made for. */}
      {group.id === 'you' ? <LifeCounter key={subjectOf(input).seat} input={input} /> : null}
      {group.commands.map((command) => (
        <Row
          key={command.id}
          command={command}
          input={input}
          open={open === command.id}
          onToggle={() => setOpen(open === command.id ? null : command.id)}
          onClose={() => setOpen(null)}
        />
      ))}
    </div>
  )
}

interface RowProps {
  command: Command
  input: PanelInput
  open: boolean
  onToggle: () => void
  onClose: () => void
}

/** One command: a button with its name and what it does, and its form in place while it is open. */
function Row({ command, input, open, onToggle, onClose }: RowProps) {
  const form = useId()
  const toggle = useRef<HTMLButtonElement>(null)
  const self = useRef<HTMLDivElement>(null)
  useRevealOnOpen(self, open)
  const close = (): void => {
    onClose()
    toggle.current?.focus({ preventScroll: true })
  }
  return (
    <div
      ref={self}
      data-command={command.id}
      data-open={open || undefined}
      className={cn('rounded-md', open && 'bg-muted')}
    >
      <RowButton
        ref={toggle}
        icon={COMMAND_ICONS[command.id]}
        label={command.id === 'life' ? MORE_LIFE.label : command.label}
        effect={command.unavailable ?? (command.id === 'life' ? MORE_LIFE.effect : command.effect)}
        open={open}
        controls={form}
        onToggle={onToggle}
      />
      {open ? (
        <Suspense fallback={null}>
          {command.id === 'look' ? (
            <LookTopBody
              id={form}
              command={command}
              input={input}
              onClose={close}
              plain={<CommandForm id={form} command={command} input={input} onClose={close} />}
            />
          ) : command.id === 'tutor' ? (
            <TutorBody
              id={form}
              input={input}
              onClose={close}
              plain={<CommandForm id={form} command={command} input={input} onClose={close} />}
            />
          ) : (
            <CommandForm id={form} command={command} input={input} onClose={close} />
          )}
        </Suspense>
      ) : null}
    </div>
  )
}

interface FormProps {
  id: string
  command: Command
  input: PanelInput
  onClose: () => void
}

/** The amount, the choice, the preview of the change and Apply; Enter applies and Escape closes. */
function CommandForm({ id, command, input, onClose }: FormProps) {
  const { feedback, send, clear } = useManualSender()
  const [draft, setDraft] = useState<PanelDraft>(() => startDraft(command, input))
  const preview = previewOf(command, draft, input)
  const ready = 'action' in preview
  const set = (next: Partial<PanelDraft>): void => {
    clear()
    setDraft((was) => ({ ...was, ...next }))
  }
  const apply = (): void => {
    if (!('action' in preview) || feedback?.state === 'sending') return
    // The row starts over once the server took the action; a refusal keeps the choices to change them.
    send(preview.action, preview.apply, () => setDraft(startDraft(command, input)))
  }
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    event.stopPropagation()
    if (event.key === 'Escape') {
      event.preventDefault()
      onClose()
    } else if (event.key === 'Enter' && !(event.target instanceof HTMLButtonElement)) {
      event.preventDefault()
      apply()
    }
  }
  return (
    <div
      id={id}
      role="group"
      aria-label={command.label}
      onKeyDown={onKeyDown}
      className="grid gap-2 px-2 pt-1 pb-2"
    >
      {command.choice === 'roll' ? (
        <RollChoice
          pick={draft.roll}
          sides={draft.sides}
          onPick={(roll) => set({ roll })}
          onSides={(sides) => set({ sides })}
        />
      ) : command.choice === undefined ? null : (
        <Choice kind={command.choice} draft={draft} set={set} offers={input.tokens ?? NO_TOKENS} />
      )}
      {command.amount === undefined ? null : (
        <AmountField
          spec={command.amount}
          label={command.amount.signed ? 'Change' : 'How many'}
          plainPresets
          value={draft.amount}
          onChange={(amount) => set({ amount })}
        />
      )}
      <p
        data-slot="command-preview"
        aria-live="polite"
        className={cn('text-sm tabular-nums', !ready && 'text-muted-foreground')}
      >
        {ready ? preview.preview : preview.problem}
      </p>
      {LASTING.has(command.id) ? (
        <p data-slot="command-lasting" className="text-xs text-muted-foreground">
          {LASTING_WORDS}
        </p>
      ) : null}
      <Button
        size="sm"
        data-slot="command-apply"
        aria-disabled={!ready || undefined}
        onClick={ready ? apply : undefined}
      >
        {ready ? preview.apply : 'Apply'}
      </Button>
      <FeedbackLine feedback={feedback} />
    </div>
  )
}

interface PartProps {
  draft: PanelDraft
  set: (next: Partial<PanelDraft>) => void
}

/** The token or the kind of mana a command makes. */
function Choice({
  kind,
  draft,
  set,
  offers,
}: PartProps & { kind: 'token' | 'mana'; offers: readonly TokenOfferView[] }) {
  if (kind === 'token') return <TOKEN.Part draft={draft} set={set} offers={offers} />
  return (
    <NativeSelect
      aria-label="Mana"
      value={draft.mana}
      onChange={(event) => set({ mana: event.currentTarget.value as ManaType })}
    >
      {MANA_KINDS.map(([mana, symbol]) => (
        <NativeSelectOption key={mana} value={mana}>
          {`${mana} {${symbol}}`}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  )
}
