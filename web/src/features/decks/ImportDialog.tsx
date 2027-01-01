import { CircleAlertIcon } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { ChangeEvent, ClipboardEvent, FormEvent } from 'react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { DecksApi } from '@/net/decks'
import type { DeckBody, DeckReport, DeckView, ImportResult } from '@/protocol/generated'
import { FormatField, NameField } from './DeckFields'
import { describeDeckError } from './errors'
import { DEFAULT_FORMAT, importSummary } from './format'
import { ImportCheck } from './ImportCheck'
import { ImportNotes } from './ImportNotes'
import {
  fileProblem,
  guessFormat,
  listProblem,
  nameFromCommanders,
  nameFromFile,
  nameProblem,
  replaceCardName,
} from './rules'
import { dropTyped, keepTyped, readTyped } from './typedDeck'

// Whole class names, so Tailwind can see them. The same edge, fill and focus as `Input`, for a block of lines.
const TEXTAREA =
  'min-h-28 w-full resize-y rounded-lg border border-input bg-background px-3 py-2 font-mono text-base text-foreground transition-colors duration-fast ease-out placeholder:text-muted-foreground disabled:cursor-not-allowed disabled:bg-muted disabled:opacity-50 aria-invalid:border-destructive'

type Step = { kind: 'list' } | { kind: 'review'; result: ImportResult; report: DeckReport | null }

interface ImportDialogProps {
  api: DecksApi
  /** The server stored the deck. */
  onSaved: (deck: DeckView) => void
  /** The dialog has closed, by Cancel, Escape or a successful save; the caller unmounts it. */
  onClosed: () => void
}

/** The lines of an import as the cards of a deck body. */
const lines = (result: ImportResult): DeckBody['cards'] =>
  result.cards.map((line) => ({
    zone: line.zone,
    oracle_id: line.card.oracle_id,
    printing_id: line.printing_id,
    count: line.count,
  }))

function Failure({ message }: { message: string }) {
  return (
    <Alert variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertDescription className="text-foreground">{message}</AlertDescription>
    </Alert>
  )
}

/** The name of a list that brings none: no commander and no file. The builder renames it. */
const UNNAMED = 'Imported deck'

/**
 * "Import deck" in two steps. First the list: a paste into the empty field or a chosen file is read at once, a typed one
 * with the button; the server reads it (nothing is saved) and detects the kind of list, in the format its copies speak for (`guessFormat`). Then the review: what was read,
 * how far the game runs it and what it breaks in the format, what was left out or not found (a misspelled line is
 * corrected in place), and the name and the format to save the deck under. The list waits in the tab until the deck is
 * saved (`typedDeck.ts`).
 */
export function ImportDialog({ api, onSaved, onClosed }: ImportDialogProps) {
  const [open, setOpen] = useState(true)
  const [step, setStep] = useState<Step>({ kind: 'list' })
  const [before] = useState(() => readTyped('import'))
  const [text, setText] = useState(before?.text ?? '')
  const [format, setFormat] = useState(before?.format ?? DEFAULT_FORMAT)
  const [suggested, setSuggested] = useState('')
  const [name, setName] = useState(before?.name ?? '')
  const [pending, setPending] = useState(false)
  const [listError, setListError] = useState<string | null>(null)
  const [nameError, setNameError] = useState<string | null>(null)
  const [formError, setFormError] = useState<string | null>(null)
  // The player chose a format, which no list changes again.
  const picked = useRef(false)
  const textRef = useRef<HTMLTextAreaElement>(null)
  const nameRef = useRef<HTMLInputElement>(null)
  const reviewRef = useRef<HTMLFormElement>(null)
  const reviewing = step.kind === 'review'
  // How many lines were corrected from the review.
  const [fixes, setFixes] = useState(0)

  useEffect(() => keepTyped('import', { name, format, text }), [name, format, text])
  async function choose(event: ChangeEvent<HTMLInputElement>): Promise<void> {
    const file = event.target.files?.[0]
    if (file === undefined) return
    const problem = fileProblem(file)
    if (problem !== null) {
      setListError(problem)
      return
    }
    let list: string
    try {
      list = await file.text()
    } catch {
      setListError('That file could not be read. Paste the list instead.')
      return
    }
    setText(list)
    const title = nameFromFile(file.name)
    setSuggested(title)
    await take(list, title)
  }

  /** A whole list pasted into the empty field, or over all of it, is read at once; anything else is the player's typing. */
  function pasted(event: ClipboardEvent<HTMLTextAreaElement>): void {
    const list = event.clipboardData.getData('text')
    const { selectionStart, selectionEnd } = event.currentTarget
    const over = selectionStart === 0 && selectionEnd === text.length
    if (pending || !over || listProblem(list) !== null) return
    event.preventDefault()
    setText(list)
    void take(list)
  }

  /** The check of what was read, so the review can name its support; null when the check does not answer. */
  async function checked(result: ImportResult, rules: string): Promise<DeckReport | null> {
    if (result.cards.length === 0) return null
    try {
      return await api.check({ deck: null, format: rules, cards: lines(result) })
    } catch {
      return null
    }
  }

  // The suggested name is replaced by typing.
  useEffect(() => {
    if (reviewing) nameRef.current?.select()
  }, [reviewing])

  // The button that was pressed is gone with its line: the focus goes to the next line to fix, else to the name.
  useEffect(() => {
    if (fixes === 0) return
    const next = reviewRef.current?.querySelector<HTMLElement>('[data-use]') ?? nameRef.current
    next?.focus()
  }, [fixes])

  /** The way to correct a line of the list from the review: the list is changed and read again. */
  const correctedTo = (from: string) =>
    replaceCardName(text, from, '') === null
      ? null
      : (to: string): void => {
          const next = replaceCardName(text, from, to)
          if (next === null || pending) return
          setText(next)
          setFormError(null)
          setPending(true)
          void readList(next)
            .then((read) => read && setFixes((count) => count + 1))
            .finally(() => setPending(false))
        }

  /** Asks the server to read `list` and shows its review; false after a failure, which is shown. */
  async function readList(list: string, title = suggested, rules = format): Promise<boolean> {
    try {
      const result = await api.importList({ text: list, source: null, format: rules })
      const report = await checked(result, rules)
      // A file name comes first; a pasted list has none, so its commanders name it.
      const found = title || nameFromCommanders(result.cards) || UNNAMED
      setName((current) => (current !== '' && current !== UNNAMED ? current : found))
      setStep({ kind: 'review', result, report })
      return true
    } catch (error) {
      setFormError(describeDeckError(error))
      return false
    }
  }

  /** Reads `list` once it can be one: what is wrong with it is said under the field. */
  async function take(list: string, title?: string): Promise<void> {
    if (pending) return
    const problem = listProblem(list)
    setListError(problem)
    setFormError(null)
    if (problem !== null) {
      textRef.current?.focus()
      return
    }
    const rules = picked.current ? format : guessFormat(list)
    setFormat(rules)
    setPending(true)
    await readList(list, title, rules)
    setPending(false)
  }

  /** Another format reads the list again: it says which lines are commanders and what the deck breaks. */
  async function changeFormat(next: string): Promise<void> {
    if (pending) return
    const before = format
    picked.current = true
    setFormat(next)
    setFormError(null)
    setPending(true)
    if (!(await readList(text, undefined, next))) setFormat(before)
    setPending(false)
  }

  async function save(event: FormEvent<HTMLFormElement>, result: ImportResult): Promise<void> {
    event.preventDefault()
    if (pending) return
    const problem = nameProblem(name)
    setNameError(problem)
    setFormError(null)
    if (problem !== null) {
      nameRef.current?.focus()
      return
    }
    const deck: DeckBody = {
      name: name.trim(),
      format,
      notes: '',
      cards: lines(result),
    }
    setPending(true)
    try {
      const stored = await api.create(deck)
      dropTyped('import')
      onSaved(stored)
      setOpen(false)
    } catch (error) {
      setFormError(describeDeckError(error))
    } finally {
      setPending(false)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!pending) setOpen(next)
      }}
      onOpenChangeComplete={(isOpen) => {
        if (!isOpen) onClosed()
      }}
    >
      <DialogContent className="max-w-xl">
        {step.kind === 'list' ? (
          <form
            noValidate
            aria-busy={pending}
            className="grid gap-4"
            onSubmit={(event) => {
              event.preventDefault()
              void take(text)
            }}
          >
            <div className="grid gap-1">
              <DialogTitle>Import a deck</DialogTitle>
              <DialogDescription>
                Paste a list from Arena, MTG Online, Moxfield or Archidekt.
              </DialogDescription>
            </div>
            {formError === null ? null : <Failure message={formError} />}
            <div className="grid gap-2">
              <Label htmlFor="import-text">Deck list</Label>
              <textarea
                ref={textRef}
                id="import-text"
                value={text}
                rows={5}
                spellCheck={false}
                readOnly={pending}
                placeholder={'4 Lightning Bolt\n20 Mountain'}
                aria-invalid={listError !== null}
                aria-describedby={listError === null ? undefined : 'import-text-problem'}
                className={TEXTAREA}
                // A list that waited from last time is whole, so the next paste takes its place.
                onFocus={(event) => {
                  if (text !== '' && text === before?.text) event.currentTarget.select()
                }}
                onPaste={pasted}
                onChange={(event) => {
                  setText(event.target.value)
                  setListError(null)
                }}
              />
              {listError === null ? null : (
                <p id="import-text-problem" className="text-sm text-destructive">
                  {listError}
                </p>
              )}
            </div>
            <div className="grid gap-2">
              <Label htmlFor="import-file">Or choose a file</Label>
              <Input
                id="import-file"
                type="file"
                accept=".txt,.dek,.csv,text/plain"
                disabled={pending}
                onChange={(event) => void choose(event)}
              />
            </div>
            <div className="flex flex-wrap justify-end gap-2">
              <Button type="button" variant="outline" onClick={() => setOpen(false)}>
                Cancel
              </Button>
              <Button type="submit" loading={pending}>
                Read list
              </Button>
            </div>
          </form>
        ) : (
          <form
            ref={reviewRef}
            noValidate
            aria-busy={pending}
            className="grid gap-4"
            onSubmit={(event) => void save(event, step.result)}
          >
            <div className="grid gap-1">
              <DialogTitle>Review the list</DialogTitle>
              <DialogDescription>{importSummary(step.result)}</DialogDescription>
            </div>
            {formError === null ? null : <Failure message={formError} />}
            {step.result.cards.length === 0 ? null : <ImportCheck report={step.report} />}
            <ImportNotes result={step.result} busy={pending} correctedTo={correctedTo} />
            {step.result.cards.length === 0 ? (
              <Alert variant="destructive" role="status">
                <CircleAlertIcon aria-hidden="true" />
                <AlertDescription className="text-foreground">
                  No cards could be read from this list. Go back and check it.
                </AlertDescription>
              </Alert>
            ) : (
              <>
                <NameField
                  id="import-name"
                  value={name}
                  problem={nameError}
                  disabled={pending}
                  inputRef={nameRef}
                  autoFocus
                  onChange={(value) => {
                    setName(value)
                    setNameError(null)
                  }}
                />
                <FormatField
                  id="import-format"
                  value={format}
                  disabled={pending}
                  onChange={(next) => void changeFormat(next)}
                />
              </>
            )}
            <div className="flex flex-wrap justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={pending}
                onClick={() => {
                  setFormError(null)
                  setStep({ kind: 'list' })
                }}
              >
                Back
              </Button>
              {step.result.cards.length === 0 ? null : (
                <Button type="submit" loading={pending}>
                  Save deck
                </Button>
              )}
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  )
}
