import { anchor } from '@/features/learn/anchors'
import { BookOpen, ChevronDown, Crosshair, EllipsisVertical, Hand, X } from 'lucide-react'
import { useContext, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import type { ReactNode } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { ReadDialog } from '@/features/reads/ReadDialog'
import { readableOf } from '@/features/reads/readable'
import type { Reading } from '@/features/reads/readable'
import { useAuth } from '@/features/auth/context'
import { Button } from '@/components/ui/button'
import { SupportMark } from '@/features/decks/SupportMark'
import { BY_HAND_TITLE } from '@/lib/byHand'
import { READ_IT, UNVERIFIED_MEANING } from '@/lib/toRead'
import { cn } from '@/lib/utils'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { costPips, costText, pricePips, typeLine } from './cardModel'
import { keywordNotes, manaSaid, rulesOf, stateFacts } from './inspect'
import { makersOf, tapsFor } from './manaMade'
import { ManaPips } from './ManaPips'
import { AbilityLine, RulesText } from './RulesText'
import { madeByWords } from './ManaMade'
import { ManaPreviewLine } from './ManaStrip'
import { PreviewCard } from './PreviewCard'
import { usePreviewFaces } from './usePreviewFaces'
import { ASPECT, INFO_COLUMN_PX, PANEL_PADDING_PX, pictureOver } from './previewFit'
import type { FitRoom } from './previewFit'
import {
  DoorList,
  FaceSwitch,
  KeywordNotes,
  NowTag,
  PreviewSection,
  RuleLines,
  StateChips,
} from './PreviewParts'
import { doingLines, PreviewDoing } from './PreviewDoing'
import { HoldTiles, MergedTexts } from './PreviewHolds'
import { holdsRoom, useHolds } from './useHolds'
import { modifierLines } from './modifiers'
import type { Hold } from './holds'
import { nextStep } from './nextStep'
import { PreviewModifiers } from './PreviewModifiers'
import { useCreatureOutlook } from './combat/drawn'
import { outlookText } from './combat/forecastText'
import { useVoicedNamer, useViewerSeat } from './names'
import { speak } from './speech'
import { usePreviewStore, usePreviewTarget } from './preview'
import { useReading } from './useReading'
import type { Dock, PreviewTarget } from './preview'
import { readingIsNew } from './holdTip'
import { pressedByKey } from './pointerRest'
import { usePreviewFit } from './previewPlace'
import { useKeepClear } from './keepClear'
import { activatedLines, combatText, controlText, zoneText } from './previewText'
import { clausesOf } from './manual/clauses'
import { useMenuStore } from './manual/menuStore'
import { useCardMark } from './prompt/marks'
import { noteName, revealedLine, revealedPlace } from './revealed'
import { combatRoleIn, playerOf } from './selectors'
import { doorWord, roomTitle } from './rooms'
import { AutoPassButton } from './AutoPassButton'
import { isStacked, shownObject, stackSummary } from './stackPreview'
import { useStackEntries, useTargetNamer } from './useStackEntries'
import { TEXT_SIZES, useTextSize } from './textSize'
import { useLinks } from './useLinks'
import { CustomPreviewBody } from './campaign/CustomPreview'
import { emblemCard, emblemShown } from './campaign/customCards'
import { KIND_WORDS, useTableContent } from './campaign/useBossAbilities'
import { SymbolText } from './SymbolText'
import { TableOptionsContext } from './tableOptions'

// Whole class names, so Tailwind can see them.
const DOCK: Record<Dock, string> = {
  right: 'right-3',
  left: 'left-3',
  top: 'inset-x-2',
  bottom: 'inset-x-2',
}

/**
 * The large view of the card under the pointer or keyboard focus, with its abilities text. It docks at the edge of
 * the screen away from its card and draws the picture up to twice the size the table gives it (`previewFit`), so it
 * never covers what it shows and the card's own text reads. It keeps off the prompt's strip and the docks
 * (`fitClear`, `keepClear`). A card held, a right click, R or a click that does nothing else pins it, and Escape, Close or a
 * press anywhere outside it closes it and does nothing else (`useReading`).
 * Nothing is subscribed to until a card is shown, so the idle preview costs a game no renders.
 */
export function CardPreview() {
  const target = usePreviewTarget()
  const [reading, setReading] = useState<Reading | null>(null)
  return (
    <>
      {target === null ? null : <ShownBody target={target} onRead={setReading} />}
      <ReadDialog
        oracleId={reading?.oracleId ?? null}
        name={reading?.name ?? ''}
        onClose={() => setReading(null)}
      />
    </>
  )
}

/**
 * The body for `target`: a custom card (one the caller names, or an emblem of a Delves fight that is one) in its frame,
 * any other card as the table shows it.
 */
function ShownBody({ target, onRead }: { target: PreviewTarget; onRead: (card: Reading) => void }) {
  const content = useTableContent()
  const name = useVoicedNamer()
  const emblem = usePlay((state) => state.objectsById[target.id])
  const owner = usePlay((state) => (emblem === undefined ? undefined : playerOf(state, emblem.owner)))
  const card = target.custom === undefined ? emblemCard(emblem, content) : undefined
  const custom =
    target.custom ??
    (card === undefined || emblem === undefined
      ? undefined
      : emblemShown(card, owner, content, speak(zoneText(emblem.zone, name)), KIND_WORDS))
  return custom === undefined ? (
    <PreviewBody target={target} onRead={onRead} />
  ) : (
    <CustomPreviewBody target={target} shown={custom} />
  )
}

/** The row of a fact under the state chips: its name in the quiet colour, then its value. */
function FactRow({ label, slot, children }: { label: string; slot?: string; children: ReactNode }) {
  return (
    <div data-slot={slot} className="contents">
      <dt className="text-muted-foreground">{label}</dt>
      <dd>{children}</dd>
    </div>
  )
}

/**
 * A quiet foot on a hovered panel whose lines run past its height. Until the player has read a few cards it names the
 * way to the rest, in the words of the device in use.
 */
function MoreHint() {
  const how = readingIsNew()
    ? pressedByKey()
      ? 'Press R to read it all'
      : 'Right-click the card to read it all'
    : null
  return (
    <div aria-hidden="true" data-slot="preview-more" className="pointer-events-none sticky bottom-0 h-0">
      <p className="absolute inset-x-0 bottom-0 -mx-3 -mb-3 flex items-center justify-center gap-1 bg-linear-to-t from-popover from-60% to-transparent px-3 pt-7 pb-2.5 text-xs font-medium text-muted-foreground">
        <ChevronDown aria-hidden="true" className="size-3.5" />
        {how ?? 'More below'}
      </p>
    </div>
  )
}

/** A window of the page, and the window a question lays its cards out in. */
const DIALOG = '[data-slot="dialog-content"]'
const CHOICES = '[data-slot="choice-overlay"], [data-slot="opening-hand"]'

/** The window matching `kind` that the card `id` stands in, or null for a card on the table. */
function windowOf(id: ObjectId, kind: string): Element | null {
  const cards = document.querySelectorAll(
    `[data-object-id="${id}"], [data-candidate="${id}"], [data-opening-card="${id}"]`,
  )
  for (const card of cards) {
    const host = card.closest(kind)
    if (host !== null) return host
  }
  return null
}

function PreviewBody({ target, onRead }: { target: PreviewTarget; onRead: (card: Reading) => void }) {
  const store = usePreviewStore()
  const { id } = target
  const live = usePlay((state) => state.objectsById[id])
  // A card shown at a reveal is drawn as it was shown, which the view may hold no longer.
  const held = target.shown ?? live
  const sourceObject = usePlay((state) =>
    held?.source === undefined ? undefined : state.objectsById[held.source],
  )
  const object = held === undefined ? undefined : shownObject(held, sourceObject)
  const gone = held === undefined
  const { pinned } = target
  useEffect(() => {
    // A pinned card that left the game would otherwise stay "shown" with nothing to draw.
    if (gone) store.dismiss()
    // A pinned preview has its own Escape (`useReading`).
    const close = (event: KeyboardEvent): void => {
      if (event.key === 'Escape' && !pinned) store.dismiss()
    }
    document.addEventListener('keydown', close)
    return () => document.removeEventListener('keydown', close)
  }, [gone, store, pinned])
  if (object === undefined || held === undefined) return null
  // The face switch starts over with every card.
  // A window of cards takes a press outside of it for a wish to close, so a card read in one is drawn in it.
  const host = pinned ? windowOf(id, DIALOG) : null
  const choice = windowOf(id, CHOICES) !== null
  const among = host !== null || choice
  const panel = (
    <PreviewPanel
      key={id}
      room={target.menu === true ? NO_ROOM : choice && !pinned ? CHOICE_ROOM : among ? WINDOW_ROOM : ROOM}
      target={target}
      held={held}
      object={object}
      sourceObject={sourceObject}
      onRead={onRead}
    />
  )
  return host === null ? panel : createPortal(panel, host)
}

interface PanelProps {
  target: PreviewTarget
  /** The room a pinned panel may take. */
  room: FitRoom
  /** The object as the view holds it. */
  held: ObjectView
  /** The object as the preview shows it: an ability on the stack as its source. */
  object: ObjectView
  sourceObject: ObjectView | undefined
  onRead: (card: Reading) => void
}

const ROOM: FitRoom = { info: INFO_COLUMN_PX, sheet: true }
/** Beside the open commands the panel stays as the hovered one stood. */
const NO_ROOM: FitRoom = {}
/** Over a window of cards it stays as narrow, so the other cards of the window stay in sight. */
const WINDOW_ROOM: FitRoom = { sheet: true }
/** A card of a question's window under the pointer: the least panel, which leaves the cards beside it to compare. */
const CHOICE_ROOM: FitRoom = { slim: true }
const NO_HOLDS: readonly Hold[] = []
/** What stands between a hovered card's first words and the list of what changes it: its name, type and state. */
const HEAD_PX = 124

function PreviewPanel({ target, room: fitRoom, held, object, sourceObject, onRead }: PanelProps) {
  const store = usePreviewStore()
  const name = useVoicedNamer()
  const { id, pinned } = target
  const entry = useStackEntries().find((candidate) => candidate.id === id)
  const targetNames = useTargetNamer()
  const role = usePlay((state) => combatRoleIn(state, id))
  const place = usePlay((state) => (state.view === null ? undefined : revealedPlace(state.view.players, id)))
  const outlook = useCreatureOutlook(id)
  const fight = usePlay((state) =>
    state.view === null
      ? null
      : combatText(state.view.combat, id, name, (other) => state.objectsById[other]?.name ?? 'a card'),
  )
  const links = useLinks(object)
  const note = useCardMark(id).note
  const reason = note?.line
  const menus = useMenuStore()
  const plays = usePlay((state) => state.seat !== null && state.view?.spectator !== true)
  const commanded =
    pinned &&
    menus !== null &&
    plays &&
    !(typeof object.zone === 'object' && 'Library' in object.zone) &&
    target.shown === undefined
  const signedIn = useAuth((state) => state.status === 'signed-in')
  const { CardAction } = useContext(TableOptionsContext)
  const clear = useKeepClear()
  const size = useTextSize()
  const factor = TEXT_SIZES.find(({ value }) => value === size)?.factor ?? 1
  const fit = usePreviewFit(target, clear, fitRoom)
  const { faces, own, flips } = usePreviewFaces(object)
  const [turned, setTurned] = useState<number | null>(null)
  const holds = useHolds(object)
  const viewer = useViewerSeat()
  const [large, setLarge] = useState<string | null>(null)
  const panel = useRef<HTMLDivElement>(null)
  const [clipped, setClipped] = useState(false)
  // oxlint-disable-next-line react-hooks/exhaustive-deps -- measured after every render; only a change is set
  useLayoutEffect(() => {
    const box = panel.current
    const over = !pinned && box !== null && box.scrollHeight > box.clientHeight + box.scrollTop + 1
    setClipped((was) => (was === over ? was : over))
  })

  // The wheel scrolls the panel (`useReading`): at its last line nothing is below.
  useEffect(() => {
    const box = panel.current
    if (box === null || pinned) return undefined
    const look = (): void => setClipped(box.scrollHeight > box.clientHeight + box.scrollTop + 1)
    box.addEventListener('scroll', look, { passive: true })
    return () => box.removeEventListener('scroll', look)
  }, [pinned])

  const shown = flips && pinned ? (turned ?? own) : own
  const other = shown !== own
  const face = faces[shown]
  const summary = isStacked(held) ? stackSummary(held, sourceObject, entry, name, targetNames) : null
  const { dock, beside } = fit
  const wide = (fit.info ?? 0) > 0
  const doors = links.doors
  const price = pricePips({ mana_cost: object.mana_cost, ...(object.halves && { halves: object.halves }) })
  const mana = other ? null : tapsFor(object)
  // An ability on the stack is told by its summary; the card drawn is its source, whose other rules stay out.
  const ability = held.kind === 'Ability'
  // The other face of a card is read as printed: the marks of the game belong to the face in use.
  const activated = other || ability ? [] : activatedLines(object, note?.usable)
  const manual = other || ability ? [] : clausesOf(object)
  const printed = doors !== undefined || ability ? null : (face?.oracle_text ?? null)
  const rules = rulesOf(object, printed, activated, manual, mana !== null)
  // The "Combat" group says whom the card attacks or blocks, so no chip repeats its part in it.
  const facts = stateFacts(
    object,
    object.zone === 'Battlefield' ? (faces[own] ?? null) : null,
    fight === null ? role : null,
  )
  const notes = keywordNotes(object, rules)
  const readable = signedIn ? readableOf(object, clausesOf(object).length) : null
  const lights = object.lights ?? []
  const stickers = object.stickers ?? []
  const makers = other ? null : makersOf(object)
  const showMana = mana !== null && (!manaSaid(mana, rules) || makers !== null)
  const hasFacts = object.cost_now !== undefined || showMana || lights.length > 0 || stickers.length > 0
  const read = (): void => {
    if (readable === null) return
    onRead(readable)
    store.dismiss()
  }
  // How a finger reaches the card's commands; a right click and M open them with the card beside them.
  const commands = (): void => {
    const opener = document.querySelector<HTMLElement>(`button[data-object-id="${id}"]`)
    const button = panel.current?.querySelector('[data-slot="preview-commands"]') ?? panel.current
    const { left, bottom } = button?.getBoundingClientRect() ?? { left: 0, bottom: 0 }
    store.dismiss()
    menus?.open({ id, x: left, y: bottom, opener })
  }
  const close = useReading(target, panel, store, commanded ? commands : undefined)
  const step = other || ability ? null : nextStep(object, printed)
  const lines =
    other || ability ? [] : [...(step === null ? [] : [step]), ...doingLines(object, links.doing ?? [])]
  // A hovered card has room for what nothing over it says; a pinned one lists every change, each pointing at its source.
  const changes = other || ability ? [] : modifierLines(object, { name, viewer }, !pinned)
  const now = <PreviewDoing lines={lines} />
  // Why the card can't be used now, or what a use of it asks.
  const why =
    reason === undefined ? null : (
      <p
        data-slot="preview-reason"
        className="w-fit rounded-md border border-border bg-muted px-2 py-1 text-sm leading-snug font-medium text-foreground"
      >
        <SymbolText text={reason.endsWith('.') ? reason : `${reason}.`} />
      </p>
    )
  const under = !wide && !beside
  const tiles = ability ? NO_HOLDS : holds
  const room = holdsRoom(tiles)
  // Below the card's name: what changes it, who adds to its mana, the rules of a token, which stand nowhere else, and the doors of a Room.
  const below = [
    ...changes.map((line) => `${line.effect} · ${line.source}`),
    ...(makers === null ? [] : ['Makes', madeByWords(makers)]),
    ...(other || ability ? [] : (object.token_rules ?? [])),
    ...(doors ?? []).map(doorWord),
  ]
  const picture = pictureOver(
    fit,
    [...(reason === undefined ? [] : [reason]), ...room.lines, ...lines, ...below],
    window.innerWidth,
    room.px + (below.length === 0 ? 0 : HEAD_PX * factor),
    factor,
  )
  const tileRow = (
    <HoldTiles holds={tiles} shown={pinned ? large : null} onShow={pinned ? setLarge : undefined} />
  )
  const high = Math.ceil(picture * ASPECT) + PANEL_PADDING_PX
  return (
    <div
      role="group"
      aria-label="Card preview"
      {...anchor('preview')}
      ref={panel}
      tabIndex={pinned ? -1 : undefined}
      data-testid="card-preview"
      data-dock={dock}
      data-layout={wide ? 'wide' : fit.sheet === true ? 'sheet' : beside ? 'beside' : 'stacked'}
      data-picture={picture}
      data-pinned={pinned || undefined}
      style={{
        top: fit.top ?? undefined,
        bottom: fit.bottom ?? undefined,
        width: fit.width ?? undefined,
        maxHeight: fit.maxHeight,
        // Beside its text the panel is as tall as its picture whatever the card says, so it never changes size.
        height: wide ? Math.min(fit.maxHeight, high) : undefined,
      }}
      className={cn(
        'fixed z-[60] rounded-xl bg-popover p-3 outline-none text-popover-foreground shadow-lg ring-1 ring-foreground/15',
        DOCK[dock],
        wide ? 'flex gap-3 overflow-hidden' : 'overflow-x-hidden overflow-y-auto',
        beside ? 'flex gap-3' : null,
        pinned ? null : 'pointer-events-none',
      )}
    >
      {/* Beside the text this column is exactly the picture wide, so the text never widens it. */}
      <div
        data-slot="preview-picture"
        className={wide || beside ? 'shrink-0' : 'mx-auto w-fit max-w-full'}
        style={wide || beside ? { width: picture } : undefined}
      >
        <PreviewCard
          object={object}
          under={pinned ? tiles.find((hold) => hold.key === large) : undefined}
          role={role}
          size={beside ? 'medium' : 'large'}
          width={picture}
          revealed={place !== undefined || target.shown !== undefined}
          shown={shown}
          shownName={face?.name}
        />
      </div>
      {/* One column that may shrink to nothing and words that break anywhere: no line widens the panel. */}
      <div
        data-slot="preview-details"
        // A column that scrolls is reached by the keyboard.
        tabIndex={wide ? 0 : undefined}
        aria-label={wide ? 'Card details' : undefined}
        role={wide ? 'region' : undefined}
        className={cn(
          'reads grid grid-cols-[minmax(0,1fr)] content-start gap-2.5 text-sm [overflow-wrap:anywhere]',
          wide
            ? 'min-w-0 flex-1 overflow-y-auto pe-1 outline-none focus-visible:ring-2 focus-visible:ring-ring'
            : null,
          beside ? 'min-w-0 flex-1' : null,
          wide || beside ? null : 'mt-3',
        )}
      >
        {/* Under its picture only the first lines show while the card is hovered: why it can't be used now and what its marks stand for come first. */}
        {under ? why : null}
        {under ? tileRow : null}
        {under ? now : null}
        <div
          data-slot="preview-head"
          className={cn(
            'flex items-start gap-2',
            pinned ? 'sticky z-10 bg-popover' : null,
            pinned ? (wide || beside ? 'top-0 pb-1' : 'top-0 -mx-3 -my-2 px-3 py-2') : null,
          )}
        >
          <div className="grid min-w-0 flex-1 gap-0.5">
            <p data-slot="preview-name" className="text-base leading-tight font-semibold">
              {other ? (face?.name ?? object.name) : roomTitle(object.name, doors)}
            </p>
            <p data-slot="preview-type" className="leading-snug text-muted-foreground">
              <span className="sr-only">Type: </span>
              {other ? (face?.type_line ?? '') : typeLine(object)}
            </p>
          </div>
          {price === null || other ? null : (
            <span data-slot="preview-cost" className="mt-0.5 shrink-0">
              <span className="sr-only">
                Mana cost: {price.map((pip) => (pip.symbol === '/' ? ' or ' : `{${pip.symbol}}`)).join('')}
              </span>
              <ManaPips
                pips={price}
                sizeClass="size-4.5 text-xs"
                label="Mana cost"
                className="[&]:inline-flex"
              />
            </span>
          )}
          {commanded ? (
            <Button
              variant="ghost"
              size="icon-sm"
              data-slot="preview-commands"
              aria-label="Commands for this card"
              title="Commands (M)"
              className="-mt-1 shrink-0"
              onClick={commands}
            >
              <EllipsisVertical aria-hidden="true" />
            </Button>
          ) : null}
          {pinned ? (
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Close preview"
              title="Close (Esc)"
              className="-mt-1 -mr-1 shrink-0"
              onClick={close}
            >
              <X aria-hidden="true" />
            </Button>
          ) : null}
        </div>
        {CardAction === undefined ? null : <CardAction id={id} pinned={pinned} done={close} />}
        {under ? null : why}
        {under ? null : tileRow}
        {flips && pinned ? <FaceSwitch faces={faces} own={own} shown={shown} onShow={setTurned} /> : null}
        {summary === null ? null : (
          <div data-slot="preview-stack" className="grid gap-1 rounded-md bg-muted px-2.5 py-2">
            <p className="font-semibold">{speak(summary.heading)}</p>
            {summary.rules.map((line, index) => (
              <p key={index} data-slot="preview-stack-rules" className="leading-snug select-text">
                <RulesText text={line} />
              </p>
            ))}
            {summary.targets.length === 0 ? null : (
              <ul aria-label="Targets" data-slot="preview-stack-targets" className="grid gap-0.5">
                {summary.targets.map((line, index) => (
                  <li key={index}>
                    <Crosshair aria-hidden="true" className="mr-1 inline size-3 align-[-1px] text-primary" />
                    <span className="sr-only">→ </span>
                    {line}
                  </li>
                ))}
              </ul>
            )}
            <AutoPassButton object={held} />
          </div>
        )}
        <StateChips
          facts={
            tiles.some((hold) => hold.kind === 'merged')
              ? facts.filter((fact) => !fact.key.startsWith('status-merged from'))
              : facts
          }
        />
        {under ? null : now}
        <PreviewModifiers object={object} lines={changes} />
        {/* What the game adds to the card: each fact named in the quiet colour. */}
        {hasFacts ? (
          <dl
            data-slot="preview-facts"
            className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 gap-y-1"
          >
            {object.cost_now === undefined ? null : (
              <FactRow label="Costs now" slot="preview-cost-now">
                <span className="sr-only">{costText(object.cost_now)}</span>
                <ManaPips
                  pips={costPips(object.cost_now)}
                  sizeClass="size-4 text-xs"
                  label="Costs now"
                  className="[&]:inline-flex"
                />
              </FactRow>
            )}
            {showMana && mana !== null ? <ManaPreviewLine gives={mana} by={makers} /> : null}
            {lights.length === 0 ? null : (
              <FactRow label="Lit up" slot="preview-lights">
                {lights.join(', ')}
              </FactRow>
            )}
            {stickers.length === 0 ? null : (
              <FactRow label="Stickers" slot="preview-stickers">
                {stickers.join('; ')}
              </FactRow>
            )}
          </dl>
        ) : null}
        {fight === null && outlook === null ? null : (
          <PreviewSection title="Combat" slot="preview-combat">
            {fight === null ? null : <p>{speak(fight)}.</p>}
            {outlook === null ? null : (
              <p data-slot="preview-forecast">Combat forecast: {outlookText(outlook)}.</p>
            )}
          </PreviewSection>
        )}
        {doors === undefined ? null : (
          <PreviewSection title="Doors">
            <DoorList object={object} doors={doors} faces={faces} usable={note?.usable ?? []} />
          </PreviewSection>
        )}
        {rules.lines.length === 0 ? null : (
          <PreviewSection title={printed === null ? 'Abilities' : 'Rules text'}>
            <RuleLines label={printed === null ? 'Abilities' : 'Rules text'} lines={rules.lines} />
          </PreviewSection>
        )}
        <MergedTexts holds={tiles} />
        {rules.extra.length === 0 ? null : (
          <PreviewSection title="Activated abilities">
            {/* The ones offered now come first in the eye: an edge, and the words "Can activate now" after them. */}
            <ul
              aria-label="Activated abilities"
              data-slot="preview-activated"
              className="grid gap-1.5 leading-snug"
            >
              {rules.extra.map((line) => (
                <li
                  key={line.key}
                  data-now={line.now || undefined}
                  className={cn('border-s-2 ps-2', line.now ? 'border-primary' : 'border-transparent')}
                >
                  <AbilityLine text={line.text} keyword={line.keyword} />
                  {line.now ? <NowTag /> : null}
                </li>
              ))}
            </ul>
          </PreviewSection>
        )}
        {rules.unplaced.length === 0 ? null : (
          <PreviewSection slot="preview-by-hand">
            <p className="flex items-center gap-1.5 text-xs font-semibold tracking-wide text-muted-foreground uppercase">
              <Hand aria-hidden="true" className="size-3.5 text-support-manual" />
              {BY_HAND_TITLE}
              <span className="sr-only">:</span>
            </p>
            <ul aria-label={BY_HAND_TITLE} className="grid gap-1.5 leading-snug">
              {rules.unplaced.map((clause, index) => (
                <li
                  key={index}
                  className="rounded-e-md border-s-2 border-support-manual bg-support-manual/12 py-1 ps-2 pe-1.5"
                >
                  <RulesText text={clause.text} />
                </li>
              ))}
            </ul>
          </PreviewSection>
        )}
        <KeywordNotes notes={notes} />
        <PreviewSection slot="preview-where">
          {place === undefined ? null : (
            <p data-slot="preview-revealed">{speak(revealedLine(place, name(object.owner)))}</p>
          )}
          {object.note === undefined ? null : <p data-slot="preview-note">{noteName(object.note)}</p>}
          <p data-slot="preview-zone">
            {speak(zoneText(object.zone, name))}. {speak(controlText(object, name))}.
          </p>
          {object.unverified === true ? (
            <p data-slot="preview-unverified" className="flex flex-wrap items-center gap-x-2 gap-y-1">
              <SupportMark support="unverified" />
              <span className="text-muted-foreground">{UNVERIFIED_MEANING}.</span>
              {readable === null ? null : (
                <button
                  type="button"
                  data-slot="preview-unverified-read"
                  className="font-medium text-primary underline-offset-2 hover:underline focus-visible:underline"
                  onClick={read}
                >
                  {READ_IT}
                </button>
              )}
            </p>
          ) : object.read === true ? (
            <p data-slot="preview-on-read" className="flex flex-wrap items-center gap-x-2 gap-y-1">
              <SupportMark support="read" />
              <span className="text-muted-foreground">Runs on a player&apos;s read.</span>
            </p>
          ) : null}
        </PreviewSection>
        {pinned && readable !== null ? (
          // Stays at the foot while the lines above it scroll.
          <div
            className={cn(
              'sticky flex flex-wrap gap-2 bg-popover pt-1',
              wide ? 'bottom-0' : '-bottom-3 -mb-3 pb-3',
            )}
          >
            <Button variant="outline" size="sm" data-slot="preview-read" onClick={read}>
              <BookOpen aria-hidden="true" />
              Read its rules
            </Button>
          </div>
        ) : null}
        {clipped ? <MoreHint /> : null}
      </div>
    </div>
  )
}
