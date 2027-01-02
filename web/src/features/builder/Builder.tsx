import { useEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { CheckIcon, SaveIcon } from 'lucide-react'
import { PageShell } from '@/components/PageShell'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { describeDeckError, isSessionEnded } from '@/features/decks/errors'
import { STATE_LABEL } from '@/features/decks/format'
import { nameProblem as checkName } from '@/features/decks/rules'
import { useQuickPlay } from '@/features/quickplay/useQuickPlay'
import { forgetHeld, heldWith } from '@/features/again/playedDeck'
import { usePageTitle } from '@/hooks/usePageTitle'
import { BY_HAND } from '@/lib/byHand'
import { cn } from '@/lib/utils'
import type { CardsApi } from '@/net/cards'
import type { DecksApi } from '@/net/decks'
import type { FixMarksApi } from '@/net/fixMarks'
import type { PrintingsApi } from '@/net/printings'
import { ArtPicker } from '@/features/cards/ArtPicker'
import type { CardHit, DeckView, DeckZone } from '@/protocol/generated'
import {
  addCard,
  bodyOf,
  copiesOf,
  decrement,
  draftOf,
  increment,
  lineIn,
  MAX_DECK_CARDS,
  moveLine,
  openingPane,
  removeLine,
  setByHand,
  setCount,
  setPrinting,
  sameDeck,
  totalOf,
} from './deckEdit'
import type { Draft, Line } from './deckEdit'
import { CardPreview } from './CardPreview'
import type { FindKind } from './CommanderSlot'
import { cardsIn, identityOf } from './identity'
import { DeckPane } from './DeckPane'
import { lineOf, noteArrival, noteLeaving, searchRowOf } from './deckTravel'
import type { DeckActions } from './DeckPane'
import { dropKept, keepDraft, readKept } from './keptDraft'
import { LeaveDialog } from './LeaveDialog'
import { SearchPane } from './SearchPane'
import { NO_FILTERS } from './search'
import type { SearchFilters } from './search'
import { useLiveCheck } from './useLiveCheck'
import { useUnsavedGuard } from './useUnsavedGuard'
import { ZONE_THE, ZONE_TO } from './zones'

type Shown = 'search' | 'deck'

// Under the M breakpoint one pane is on screen and this switch changes which; both stay mounted, so the search keeps
// its text, page and place when the deck is looked at.
function ViewSwitch({
  shown,
  onChange,
  count,
  save,
}: {
  shown: Shown
  onChange: (next: Shown) => void
  count: number
  /** Save, for the search: the deck's own save bar is on the other side. */
  save: ReactNode
}) {
  return (
    <div role="group" aria-label="Show" className="flex gap-2 *:min-w-0 *:flex-1 lg:hidden">
      <Button
        type="button"
        variant={shown === 'search' ? 'default' : 'outline'}
        aria-pressed={shown === 'search'}
        onClick={() => onChange('search')}
      >
        Search
      </Button>
      <Button
        type="button"
        variant={shown === 'deck' ? 'default' : 'outline'}
        aria-pressed={shown === 'deck'}
        data-travel-target="deck"
        onClick={() => onChange('deck')}
      >
        Deck <span className="tabular-nums">{count}</span>
      </Button>
      {shown === 'search' ? save : null}
    </div>
  )
}

interface BuilderProps {
  /** The deck as the server has it; the builder edits a copy. */
  view: DeckView
  api: DecksApi
  cards: CardsApi
  /** The fix-mark endpoints; with them a card's preview offers "Mark important to fix". */
  fixMarks?: FixMarksApi
  /** The art endpoints; with them a card's picture opens the art picker, whose choice is saved at once. */
  printings?: PrintingsApi
}

/**
 * The deck builder for one stored deck: card search beside the deck. Edits stay in the browser until Save sends the
 * whole deck; the server checks it and answers the report that the deck pane then shows, with the marker. While the
 * draft's cards differ from the saved ones the deck is checked live (`useLiveCheck`), so the counts, marks and reasons
 * follow the draft. A card's name opens its preview; its picture opens the art picker, whose choice is stored at once
 * for a line the server holds and kept in the draft for one it does not hold yet. Unsaved changes are kept in the browser
 * (`keptDraft.ts`) and come back with a note; leaving with them offers to save first. From the `sm` breakpoint
 * the page is as tall as the window under the header and the two panes scroll inside their own regions; under `lg` a
 * Search or Deck switch shows one at a time.
 */
export function Builder({ view, api, cards, fixMarks, printings }: BuilderProps) {
  const [stored, setStored] = useState(() => ({ view, draft: draftOf(view) }))
  // Changes this browser kept from an earlier visit come back as they were left.
  const [draft, setDraft] = useState<Draft>(() => readKept(view.id) ?? stored.draft)
  const [restored, setRestored] = useState(() => !sameDeck(draft, stored.draft))
  const [kept, setKept] = useState(true)
  const [held, setHeld] = useState(() => heldWith(view.id))
  const [saving, setSaving] = useState(false)
  const [saveError, setSaveError] = useState<{
    message: string
    sessionEnded: boolean
    deckId: string
  } | null>(null)
  const [nameProblem, setNameProblem] = useState<string | null>(null)
  const [announcement, setAnnouncement] = useState('')
  const [shown, setShown] = useState<Shown>(() => openingPane(draft))
  // The card whose preview is open, kept after it closes so it fades out whole, and the control that opened it.
  const [preview, setPreview] = useState<{ card: CardHit; open: boolean } | null>(null)
  const opener = useRef<HTMLElement | null>(null)
  const [preferred, setPreferred] = useState<Record<string, string>>({})
  const [artFor, setArtFor] = useState<{ zone: DeckZone; card: CardHit } | null>(null)

  useEffect(() => {
    if (printings === undefined) return
    let live = true
    // Without the preferred art the default stands; nothing to report.
    printings.preferred().then(
      (found) => {
        if (live) setPreferred(found)
      },
      () => undefined,
    )
    return () => {
      live = false
    }
  }, [printings])
  const nameRef = useRef<HTMLInputElement>(null)
  const savingRef = useRef(false)
  // The search the commander slot asked for.
  const [seed, setSeed] = useState<{ id: number; filters: SearchFilters } | null>(null)

  const dirty = !sameDeck(draft, stored.draft)
  const commanders = draft.format === 'commander' ? cardsIn(draft.lines, 'commander') : []
  const commanderIdentity = commanders.length === 0 ? null : identityOf(commanders)
  const check = useLiveCheck(api, { draft: stored.draft, report: stored.view.report }, draft)
  usePageTitle(`Edit ${stored.view.name}`)
  const quick = useQuickPlay()
  const deckId = stored.view.id
  useEffect(() => {
    if (dirty) setKept(keepDraft(deckId, draft))
    else {
      dropKept(deckId)
      setRestored(false)
    }
  }, [deckId, dirty, draft])
  const blocker = useUnsavedGuard(dirty, kept)

  const nameOf = (zone: DeckZone, oracleId: string): string =>
    lineIn(draft, zone, oracleId)?.card.name ?? 'The card'

  // Any card may be put in the command zone: one that cannot lead is named in the legality warning.
  function lead(card: CardHit, from: DeckZone | null): void {
    if (lineIn(draft, 'commander', card.oracle_id) !== undefined) {
      setAnnouncement(`${card.name} is already a commander of this deck.`)
      return
    }
    noteArrival(
      'commander',
      card.oracle_id,
      card.name,
      from === null ? searchRowOf(card.oracle_id) : lineOf(from, card.oracle_id),
    )
    setDraft((current) =>
      from === null
        ? addCard(current, card, 'commander')
        : moveLine(current, from, card.oracle_id, 'commander', 1),
    )
    setAnnouncement(`${card.name} is now a commander.`)
    // The search for a commander is over: its filter would hide every other card of the deck.
    if (seed !== null && seed.filters !== NO_FILTERS) setSeed({ id: seed.id + 1, filters: NO_FILTERS })
  }

  function find(kind: FindKind): void {
    const filters: SearchFilters =
      kind === 'commander'
        ? { ...NO_FILTERS, type: 'legendary creature' }
        : kind === 'partner'
          ? { ...NO_FILTERS, text: 'partner', type: 'legendary creature' }
          : { ...NO_FILTERS, type: 'background' }
    setSeed((current) => ({ id: (current?.id ?? 0) + 1, filters }))
    setShown('search')
  }

  function add(card: CardHit, zone: DeckZone): void {
    if (zone === 'commander' && draft.format === 'commander') {
      lead(card, null)
      return
    }
    const next = addCard(draft, card, zone)
    if (next === draft) {
      setAnnouncement(`The deck is at its limit of ${MAX_DECK_CARDS} cards.`)
      return
    }
    noteArrival(zone, card.oracle_id, card.name, searchRowOf(card.oracle_id))
    setDraft(next)
    const copies = copiesOf(next, card.oracle_id, zone)
    setAnnouncement(`Added ${card.name} to ${ZONE_THE[zone]}: ${copies} ${copies === 1 ? 'copy' : 'copies'}.`)
  }

  function showPreview(card: CardHit, from: HTMLElement): void {
    opener.current = from
    setPreview({ card, open: true })
  }

  const artOf = (line: Line): string | null => line.printingId ?? preferred[line.card.oracle_id] ?? null

  function openArt(line: Line, from: HTMLElement | null): void {
    opener.current = from
    setArtFor({ zone: line.zone, card: line.card })
  }

  // A line the server holds is stored at once, and the saved copy follows, so the choice never reads as unsaved.
  async function chooseArt(
    zone: DeckZone,
    card: CardHit,
    printingId: string | null,
    everywhere: boolean,
  ): Promise<void> {
    if (printings === undefined) return
    const id = card.oracle_id
    if (lineIn(stored.draft, zone, id) !== undefined) {
      await printings.setLine(stored.view.id, zone, id, printingId)
      setStored((current) => ({ ...current, draft: setPrinting(current.draft, zone, id, printingId) }))
    }
    setDraft((current) => setPrinting(current, zone, id, printingId))
    if (everywhere) {
      await printings.prefer(id, printingId)
      setPreferred((current) => {
        const { [id]: _, ...rest } = current
        return printingId === null ? rest : { ...rest, [id]: printingId }
      })
    }
    setAnnouncement(
      printingId === null ? `${card.name} shows its default art.` : `Saved the art of ${card.name}.`,
    )
  }

  // Whether the deck stands saved as it is on the screen.
  async function save(): Promise<boolean> {
    if (savingRef.current) return false
    if (!dirty) return true
    const problem = checkName(draft.name)
    setNameProblem(problem)
    if (problem !== null) {
      nameRef.current?.focus()
      return false
    }
    savingRef.current = true
    setSaving(true)
    setSaveError(null)
    const sent = draft
    try {
      const saved = await api.update(stored.view.id, bodyOf(sent))
      const fresh = draftOf(saved)
      setStored({ view: saved, draft: fresh })
      // Edits made while the save was in flight stay as they are; otherwise the draft is what the server stored.
      setDraft((current) => (current === sent ? fresh : current))
      setAnnouncement(`Saved “${saved.name}”: ${STATE_LABEL[saved.state]}.`)
      return true
    } catch (error) {
      setSaveError({
        message: describeDeckError(error),
        sessionEnded: isSessionEnded(error),
        deckId: stored.view.id,
      })
      return false
    } finally {
      savingRef.current = false
      setSaving(false)
    }
  }

  const actions: DeckActions = {
    rename: (name) => {
      setDraft((current) => ({ ...current, name }))
      setNameProblem(null)
    },
    setFormat: (format) => setDraft((current) => ({ ...current, format })),
    save: () => void save(),
    mend: (mend) => {
      setDraft(mend.apply)
      setAnnouncement(`${mend.label}: done.`)
    },
    play: (from, choose) => {
      const { id } = stored.view
      const { name, format } = draft
      void save().then((saved) => {
        if (saved) (choose ? quick.play : quick.start)({ id, name, format }, from)
      })
    },
    increment: (zone, id) => setDraft((current) => increment(current, zone, id)),
    decrement: (zone, id) => {
      const line = lineIn(draft, zone, id)
      if (line?.count === 1) noteLeaving(zone, id)
      setDraft((current) => decrement(current, zone, id))
      if (line?.count === 1) setAnnouncement(`Removed ${line.card.name} from ${ZONE_THE[zone]}.`)
    },
    setCount: (zone, id, count) => {
      if (count === 0) actions.remove(zone, id)
      else {
        const next = setCount(draft, zone, id, count)
        setDraft(next)
        setAnnouncement(`${copiesOf(next, id, zone)} ${nameOf(zone, id)} in ${ZONE_THE[zone]}.`)
      }
    },
    remove: (zone, id) => {
      noteLeaving(zone, id)
      setAnnouncement(`Removed ${nameOf(zone, id)} from ${ZONE_THE[zone]}.`)
      setDraft((current) => removeLine(current, zone, id))
    },
    move: (zone, id, to, count) => {
      const card = lineIn(draft, zone, id)?.card
      if (to === 'commander' && draft.format === 'commander' && card !== undefined) {
        lead(card, zone)
        return
      }
      // The copies travel from their line into the other zone's; a line moved whole leaves its group.
      const from = lineIn(draft, zone, id)
      if (from !== undefined && zone !== to) noteArrival(to, id, from.card.name, lineOf(zone, id))
      if (from !== undefined && zone !== to && (count === undefined || count >= from.count))
        noteLeaving(zone, id)
      setAnnouncement(`Moved ${nameOf(zone, id)} to ${ZONE_TO[to]}.`)
      setDraft((current) => moveLine(current, zone, id, to, count))
    },
    byHand: (id, on) => {
      const name = draft.lines.find((line) => line.card.oracle_id === id)?.card.name ?? 'the card'
      setAnnouncement(on ? `${name} is ${BY_HAND}.` : `${name} is played by the rules again.`)
      setDraft((current) => setByHand(current, id, on))
    },
    preview: showPreview,
    ...(printings === undefined ? {} : { art: { of: artOf, choose: openArt } }),
  }
  const previewLine =
    preview === null || printings === undefined
      ? undefined
      : draft.lines.find((line) => line.card.oracle_id === preview.card.oracle_id)
  const artTarget =
    artFor === null
      ? null
      : (() => {
          const line = lineIn(draft, artFor.zone, artFor.card.oracle_id)
          return { oracleId: artFor.card.oracle_id, name: artFor.card.name, chosen: line?.printingId ?? null }
        })()

  return (
    // As high as the window under the header, and never so low that the panes have no room for a row of cards: a short
    // window (a zoomed desktop, a laptop under browser bars) scrolls the page instead.
    <PageShell
      width="wider"
      className="flex flex-col gap-3 py-4 not-low:sm:h-[calc(100dvh-3.5rem-1px)] not-low:sm:min-h-160 sm:py-4"
    >
      <h1 className="sr-only">Edit {stored.view.name}</h1>
      <ViewSwitch
        shown={shown}
        onChange={setShown}
        count={totalOf(draft)}
        save={
          <Button
            type="button"
            variant={dirty ? 'row' : 'outline'}
            data-slot="search-save"
            loading={saving}
            aria-disabled={!dirty || undefined}
            aria-label={dirty ? 'Save the deck' : undefined}
            // A name or a refusal that stands in the way is said in the deck pane.
            onClick={() =>
              dirty &&
              void save().then((saved) => {
                if (!saved) setShown('deck')
              })
            }
          >
            {saving ? null : dirty ? <SaveIcon aria-hidden="true" /> : <CheckIcon aria-hidden="true" />}
            {dirty ? 'Save' : 'Saved'}
          </Button>
        }
      />
      {restored && dirty ? (
        <Alert
          role="status"
          data-slot="kept-draft"
          className="flex flex-wrap items-center gap-x-3 gap-y-2 py-2"
        >
          <AlertDescription className="min-w-0 flex-1 text-foreground">
            Your changes from last time are here, not saved yet.
          </AlertDescription>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => {
              setDraft(stored.draft)
              setNameProblem(null)
              setAnnouncement('The deck is as it was saved.')
            }}
          >
            Back to the saved deck
          </Button>
        </Alert>
      ) : null}
      <div className="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] gap-4 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <SearchPane
          api={cards}
          draft={draft}
          onAdd={add}
          onPreview={showPreview}
          commanderIdentity={commanderIdentity}
          seed={seed}
          fixMarks={fixMarks}
          className={cn(shown === 'search' ? 'flex' : 'hidden', 'lg:flex')}
        />
        <DeckPane
          draft={draft}
          deckId={stored.view.id}
          state={stored.view.state}
          check={check}
          dirty={dirty}
          saving={saving}
          nameProblem={nameProblem}
          saveError={saveError}
          nameRef={nameRef}
          actions={actions}
          onFind={find}
          fixMarks={fixMarks}
          onShowHand={() => setShown('deck')}
          held={held}
          onHeldSeen={() => {
            forgetHeld()
            setHeld([])
          }}
          playsAtOnce={quick.atOnce}
          starting={quick.starting !== null}
          className={cn(shown === 'search' ? 'hidden' : 'flex', 'lg:flex')}
        />
      </div>
      <p role="status" className="sr-only">
        {announcement}
      </p>
      <CardPreview
        card={preview?.card ?? null}
        open={preview?.open === true}
        api={cards}
        fixMarks={fixMarks}
        finalFocus={opener}
        onClose={() => setPreview((current) => current && { ...current, open: false })}
        {...(previewLine === undefined
          ? {}
          : {
              art: {
                printingId: artOf(previewLine),
                choose: () => {
                  setPreview((current) => current && { ...current, open: false })
                  openArt(previewLine, opener.current)
                },
              },
            })}
      />
      {printings === undefined ? null : (
        <ArtPicker
          target={artTarget}
          api={printings}
          offerEverywhere
          onChoose={(printingId, everywhere) =>
            artFor === null ? Promise.resolve() : chooseArt(artFor.zone, artFor.card, printingId, everywhere)
          }
          onClose={() => {
            setArtFor(null)
            opener.current?.focus()
          }}
        />
      )}
      {quick.dialog}
      <LeaveDialog blocker={blocker} name={draft.name} kept={kept} saving={saving} onSave={save} />
    </PageShell>
  )
}
