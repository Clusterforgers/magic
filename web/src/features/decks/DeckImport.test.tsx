// Goal: Import deck reads a list in two steps: a whole list pasted into the empty field and a chosen file are read at once, a typed or added one with the button, it refuses an empty, over-long or oversized list before sending, lets the server detect the kind of list, reads it again when the format changes in the review, then shows what was read together with the ignored parts, the lines no card was found for and the lines that were no entries, and saves the resolved cards under a name only after the review; failures stay in the dialog with their reason, and the list waits in the tab until it is saved.
import { screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import {
  cardHit,
  deckError,
  deckItem,
  importResult,
  legalityIssue,
  lineOf,
  oracleIdOf,
  reportCard,
  reportOf,
} from './fakeDecks'
import { MAX_IMPORT_FILE_BYTES, MAX_IMPORT_LINES } from './rules'
import { readTyped } from './typedDeck'
import { jsonResponse } from '@/test-utils/fakeFetch'
import { listed, renderDecks, requests } from './renderDecks'

type App = Awaited<ReturnType<typeof renderDecks>>

const dialog = () => screen.queryByRole('dialog')
const listField = () => screen.getByLabelText('Deck list')
const readButton = () => screen.getByRole('button', { name: 'Read list' })
const nameField = () => screen.getByLabelText('Deck name')
const LIST = '4 Lightning Bolt\n20 Mountain'

async function openImport(script: Parameters<typeof renderDecks>[0] = {}) {
  const app = await renderDecks({ decks: [deckItem({ name: 'Atraxa' })], ...script })
  await listed()
  // An empty list has a second "Import deck" in its empty state; the first is the toolbar's.
  await app.user.click(screen.getAllByRole('button', { name: 'Import deck' })[0] as HTMLElement)
  const form = await screen.findByRole('dialog', { name: 'Import a deck' })
  return { ...app, form }
}

async function paste(app: App, text: string) {
  await app.user.click(listField())
  await app.user.paste(text)
}

/** Pastes `list`, which is read at once, and resolves in the review step. */
async function review(app: App, list = LIST) {
  await paste(app, list)
  return screen.findByRole('dialog', { name: 'Review the list' })
}

/** Chooses another format in the review and waits until the list was read in it. */
async function chooseFormat(app: App, format: string) {
  await app.user.selectOptions(screen.getByLabelText('Format'), format)
  await waitFor(() => expect(app.server.imports.at(-1)?.format).toBe(format))
  await waitFor(() => expect(screen.getByLabelText('Format')).toBeEnabled())
}

describe('a list that is not saved yet', () => {
  const again = async (app: App) => {
    await app.user.keyboard('{Escape}')
    await waitFor(() => expect(dialog()).toBeNull())
    await app.user.click(screen.getAllByRole('button', { name: 'Import deck' })[0] as HTMLElement)
    await screen.findByRole('dialog', { name: 'Import a deck' })
  }

  it('is there when the dialog opens again, and the next paste takes its place', async () => {
    const app = await openImport()
    await review(app)
    await again(app)
    expect(listField()).toHaveValue(LIST)
    await waitFor(() => expect(listField()).toHaveFocus())
    await app.user.paste('3 Lightning Bolt\n21 Mountain')
    await screen.findByRole('dialog', { name: 'Review the list' })
    expect(app.server.imports.at(-1)?.text).toBe('3 Lightning Bolt\n21 Mountain')
  })

  it('is gone once the deck is saved', async () => {
    const app = await openImport()
    await review(app)
    expect(readTyped('import')?.text).toBe(LIST)
    await app.user.click(screen.getByRole('button', { name: 'Save deck' }))
    await waitFor(() => expect(readTyped('import')).toBeNull())
  })
})

describe('the first step', () => {
  it('opens on the list, with a way to choose a file and nothing else to decide', async () => {
    const { form } = await openImport()
    await waitFor(() => expect(listField()).toHaveFocus())
    expect(within(form).queryByLabelText('Format')).toBeNull()
    expect(within(form).getByLabelText('Or choose a file')).toHaveAttribute('type', 'file')
  })

  it('sends nothing on Cancel and on Escape', async () => {
    const { user, form, server } = await openImport()
    await user.click(within(form).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(dialog()).toBeNull())
    await user.click(screen.getAllByRole('button', { name: 'Import deck' })[0] as HTMLElement)
    await screen.findByRole('dialog', { name: 'Import a deck' })
    await user.keyboard('{Escape}')
    await waitFor(() => expect(dialog()).toBeNull())
    expect(requests(server.calls)).toEqual(['GET /api/decks'])
  })

  it.each([
    ['nothing', '', /paste a deck list or choose a file/i],
    ['only blank lines', '\n\n  \n', /paste a deck list or choose a file/i],
    [
      'more lines than the server reads',
      Array.from({ length: MAX_IMPORT_LINES + 1 }, () => '1 Island').join('\n'),
      /at most 1,000 lines \(this one has 1,001\)/,
    ],
    ['more characters than the server reads', 'x'.repeat(100_001), /at most 100,000 characters/],
  ])('refuses %s with words, sends nothing, and puts the focus on the list', async (_what, text, words) => {
    const app = await openImport()
    if (text !== '') await paste(app, text)
    await app.user.click(readButton())
    expect(await screen.findByText(words)).toBeInTheDocument()
    expect(listField()).toHaveAttribute('aria-invalid', 'true')
    expect(listField()).toHaveAccessibleDescription(words)
    expect(listField()).toHaveFocus()
    expect(app.server.imports).toEqual([])
  })

  it('reads a pasted list at once: the text as it is and no kind, so the server detects it', async () => {
    const app = await openImport()
    await review(app)
    expect(app.server.imports).toEqual([{ text: LIST, source: null, format: 'freeform' }])
    const sent = app.server.calls.find((call) => call.url === '/api/decks/import')
    expect(sent?.init?.credentials).toBe('include')
  })

  it('leaves a typed list, and a paste into it, to the button', async () => {
    const app = await openImport()
    await app.user.type(listField(), '1 Duress{Enter}')
    await app.user.paste(LIST)
    expect(listField()).toHaveValue(`1 Duress\n${LIST}`)
    expect(app.server.imports).toEqual([])
    await app.user.click(readButton())
    await screen.findByRole('dialog', { name: 'Review the list' })
    expect(app.server.imports.map((sent) => sent.text)).toEqual([`1 Duress\n${LIST}`])
  })

  it('reads a chosen file at once and suggests its name for the deck', async () => {
    const app = await openImport()
    const file = new File(['4 Lightning Bolt\n'], 'Burn Deck.txt', { type: 'text/plain' })
    await app.user.upload(screen.getByLabelText('Or choose a file'), file)
    await screen.findByRole('dialog', { name: 'Review the list' })
    expect(nameField()).toHaveValue('Burn Deck')
    expect(app.server.imports.map((sent) => sent.text)).toEqual(['4 Lightning Bolt\n'])
  })

  it('refuses a file larger than the server reads and leaves the list as it was', async () => {
    const app = await openImport()
    await app.user.type(listField(), LIST)
    const big = new File(['x'], 'big.txt', { type: 'text/plain' })
    Object.defineProperty(big, 'size', { value: MAX_IMPORT_FILE_BYTES + 1 })
    await app.user.upload(screen.getByLabelText('Or choose a file'), big)
    expect(await screen.findByText(/too big for a deck list/i)).toBeInTheDocument()
    expect(listField()).toHaveValue(LIST)
  })

  it('keeps the pasted text and says why when the server cannot read the request', async () => {
    const app = await openImport({
      override: { import: () => deckError(400, 'invalid_request', 'the list is at most 1000 lines') },
    })
    await paste(app, LIST)
    expect(await within(app.form).findByRole('alert')).toHaveTextContent('The list is at most 1000 lines.')
    expect(listField()).toHaveValue(LIST)
    await waitFor(() => expect(readButton()).toBeEnabled())
    expect(readButton()).not.toHaveAttribute('aria-busy')
  })

  it('sends once when the button is pressed while the server reads a paste', async () => {
    const release: { current: (() => void) | null } = { current: null }
    const app = await openImport({
      override: {
        import: () =>
          new Promise<Response>((resolve) => {
            release.current = () => resolve(deckError(500, 'internal', 'boom'))
          }),
      },
    })
    await paste(app, LIST)
    await app.user.click(readButton())
    expect(app.server.imports).toHaveLength(1)
    expect(readButton()).toHaveAttribute('aria-busy', 'true')
    release.current?.()
    await screen.findByRole('alert')
  })
})

describe('the review', () => {
  it('says what was read and asks for a name, on the name', async () => {
    const app = await openImport({ importResult: importResult() })
    const form = await review(app)
    expect(within(form).getByText('Read as Arena: 24 cards.')).toBeInTheDocument()
    await waitFor(() => expect(nameField()).toHaveFocus())
    expect(within(form).getByLabelText('Format')).toHaveValue('freeform')
    expect(within(form).queryByRole('status')).toBeNull()
  })

  it('shows the parts of the list that are not deck cards, with their names and sizes', async () => {
    const app = await openImport({
      importResult: importResult({
        source: 'moxfield',
        ignored: [
          { name: 'Maybeboard', count: 12 },
          { name: 'Stickers', count: 1 },
        ],
      }),
    })
    const form = await review(app)
    const note = within(form)
      .getByText('Left out of the deck')
      .closest('[data-note="ignored"]') as HTMLElement
    expect(note).toHaveAttribute('role', 'status')
    expect(note).toHaveTextContent('Maybeboard (12 cards) is not part of the deck.')
    expect(note).toHaveTextContent('Stickers (1 card) is not part of the deck.')
    expect(within(form).getByText('Read as Moxfield: 24 cards.')).toBeInTheDocument()
  })

  it.each([
    [['Sol Ring'], '1 card gets its usual art', 'not known for Sol Ring.'],
    [['Sol Ring', 'Bad Moon'], '2 cards get their usual art', 'not known for Sol Ring; Bad Moon.'],
  ])('says whose set and number are not known: %j', async (names, title, words) => {
    const app = await openImport({ importResult: importResult({ other_art: names }) })
    const form = await review(app)
    const note = within(form).getByText(title).closest('[data-note="other-art"]')
    expect(note).toHaveTextContent(words)
  })

  it('lists the lines no card was found for, with the names that might have been meant, and the lines that were no entries', async () => {
    const app = await openImport({
      importResult: importResult({
        unresolved: [
          {
            name: 'Lightening Bolt',
            count: 2,
            zone: 'main',
            reason: 'unknown_card',
            message: 'no card has this name',
            suggestions: [
              { oracle_id: 'a', name: 'Lightning Bolt' },
              { oracle_id: 'b', name: 'Lightning Helix' },
            ],
          },
          {
            name: 'Bolt',
            count: 1,
            zone: 'sideboard',
            reason: 'ambiguous_name',
            message: 'several cards match',
            suggestions: [],
          },
        ],
        problems: [{ line: 7, message: 'no count' }],
      }),
    })
    const form = await review(app)
    const missing = within(form)
      .getByText(/2 lines were not found and are left out of the deck/)
      .closest('[data-note]') as HTMLElement
    expect(missing).toHaveTextContent(
      '2 Lightening Bolt: no card has this name. Did you mean Lightning Bolt, Lightning Helix?',
    )
    expect(missing).toHaveTextContent('1 Bolt: several cards match')
    expect(missing).not.toHaveTextContent('Did you mean Bolt')
    const problems = within(form).getByText('1 line is no card entry').closest('[data-note]') as HTMLElement
    expect(problems).toHaveTextContent('Line 7: no count')
  })

  it('corrects a misspelled line with one press: the changed list is read again and the focus goes on', async () => {
    const missing = {
      name: 'Lightening Bolt',
      count: 2,
      zone: 'main' as const,
      reason: 'unknown_card' as const,
      message: 'no card has this name',
      suggestions: [{ oracle_id: 'a', name: 'Lightning Bolt' }],
    }
    const app = await openImport({
      override: {
        import: (call) =>
          jsonResponse(
            200,
            importResult({ unresolved: String(call.init?.body).includes('Lightening') ? [missing] : [] }),
          ),
      },
    })
    const form = await review(app, '2 Lightening Bolt\n20 Mountain')
    await app.user.click(within(form).getByRole('button', { name: 'Use Lightning Bolt for Lightening Bolt' }))
    await waitFor(() => expect(form.querySelector('[data-note="unresolved"]')).toBeNull())
    expect(app.server.imports.map((sent) => sent.text)).toEqual([
      '2 Lightening Bolt\n20 Mountain',
      '2 Lightning Bolt\n20 Mountain',
    ])
    await waitFor(() => expect(nameField()).toHaveFocus())
  })

  it('says "1 line was" for a single line', async () => {
    const app = await openImport({
      importResult: importResult({
        unresolved: [
          {
            name: 'Foo',
            count: 1,
            zone: 'main',
            reason: 'unknown_card',
            message: 'no such card',
            suggestions: [],
          },
        ],
      }),
    })
    const form = await review(app)
    expect(within(form).getByText('1 line was not found and is left out of the deck')).toBeInTheDocument()
  })

  it('reads the list again in another format, with the name kept', async () => {
    const app = await openImport()
    await review(app)
    await app.user.clear(nameField())
    await app.user.type(nameField(), 'Mine')
    await chooseFormat(app, 'pauper')
    expect(app.server.imports).toEqual([
      { text: LIST, source: null, format: 'freeform' },
      { text: LIST, source: null, format: 'pauper' },
    ])
    expect(nameField()).toHaveValue('Mine')
  })

  it('stays in its format, with the reason, when the list cannot be read in another', async () => {
    let reads = 0
    const app = await openImport({
      override: {
        import: () => {
          reads += 1
          return reads === 1 ? jsonResponse(200, importResult()) : deckError(500, 'internal', 'boom')
        },
      },
    })
    const form = await review(app)
    await app.user.selectOptions(screen.getByLabelText('Format'), 'pauper')
    expect(await within(form).findByRole('alert')).toBeInTheDocument()
    expect(screen.getByLabelText('Format')).toHaveValue('freeform')
  })

  it('goes back to the list with the text and the format kept', async () => {
    const app = await openImport()
    const form = await review(app)
    await chooseFormat(app, 'pauper')
    await app.user.click(within(form).getByRole('button', { name: 'Back' }))
    await screen.findByRole('dialog', { name: 'Import a deck' })
    expect(listField()).toHaveValue(LIST)
    await app.user.click(readButton())
    await screen.findByRole('dialog', { name: 'Review the list' })
    expect(screen.getByLabelText('Format')).toHaveValue('pauper')
  })

  it('has nothing to save when no card could be read, and says so', async () => {
    const app = await openImport({ importResult: importResult({ cards: [] }) })
    const form = await review(app)
    expect(within(form).getByText(/no cards could be read from this list/i)).toBeInTheDocument()
    expect(within(form).queryByRole('button', { name: 'Save deck' })).toBeNull()
    expect(within(form).queryByLabelText('Deck name')).toBeNull()
    expect(within(form).getByRole('button', { name: 'Back' })).toBeInTheDocument()
  })
})

describe('saving', () => {
  it('needs a name the server would take, and sends nothing without one', async () => {
    const app = await openImport()
    const form = await review(app)
    // A list that brings no name has one to be going on with, selected so that typing replaces it.
    expect(nameField()).toHaveValue('Imported deck')
    await app.user.clear(nameField())
    await app.user.click(within(form).getByRole('button', { name: 'Save deck' }))
    expect(await within(form).findByText(/enter a name for the deck/i)).toBeInTheDocument()
    expect(nameField()).toHaveAttribute('aria-invalid', 'true')
    expect(nameField()).toHaveFocus()
    expect(app.server.created).toEqual([])
  })

  it('saves the resolved cards zone by zone, with their printings, under the trimmed name, then opens the deck in the builder', async () => {
    const app = await openImport({
      importResult: importResult({
        cards: [
          lineOf('Lightning Bolt', 4),
          lineOf('Mountain', 20, { printing_id: 'printing-1' }),
          lineOf('Duress', 2, { zone: 'sideboard' }),
          lineOf('Tormod, the Desecrator', 1, { zone: 'commander' }),
        ],
      }),
    })
    const form = await review(app)
    // A pasted list has no file name, so its commander names it until the player types another.
    expect(nameField()).toHaveValue('Tormod, the Desecrator')
    await app.user.clear(nameField())
    await app.user.type(nameField(), '  Imported Burn  ')
    await app.user.click(within(form).getByRole('button', { name: 'Save deck' }))
    await waitFor(() => expect(dialog()).toBeNull())
    expect(app.server.created).toEqual([
      {
        name: 'Imported Burn',
        format: 'freeform',
        notes: '',
        cards: [
          { zone: 'main', oracle_id: 'oracle-lightning-bolt', printing_id: null, count: 4 },
          { zone: 'main', oracle_id: 'oracle-mountain', printing_id: 'printing-1', count: 20 },
          { zone: 'sideboard', oracle_id: 'oracle-duress', printing_id: null, count: 2 },
          { zone: 'commander', oracle_id: 'oracle-tormod-the-desecrator', printing_id: null, count: 1 },
        ],
      },
    ])
    await waitFor(() => expect(app.router.state.location.pathname).toBe('/decks/made-1'))
    expect(requests(app.server.calls)).toEqual([
      'GET /api/decks',
      'POST /api/decks/import',
      'POST /api/decks/check',
      'POST /api/decks',
    ])
  })

  it('saves in the format chosen in the review, under a name typed over the suggested one', async () => {
    const app = await openImport()
    await review(app)
    await chooseFormat(app, 'legacy')
    await app.user.clear(nameField())
    await app.user.type(nameField(), 'Legacy Burn{Enter}')
    await waitFor(() => expect(app.server.created[0]?.format).toBe('legacy'))
    expect(app.server.created[0]?.name).toBe('Legacy Burn')
    await waitFor(() => expect(app.router.state.location.pathname).toBe('/decks/made-1'))
  })

  it('does not replace a name the user typed with the file name when the list is read again', async () => {
    const app = await openImport()
    const file = new File(['4 Lightning Bolt\n'], 'Burn Deck.txt', { type: 'text/plain' })
    await app.user.upload(screen.getByLabelText('Or choose a file'), file)
    const form = await screen.findByRole('dialog', { name: 'Review the list' })
    await app.user.clear(nameField())
    await app.user.type(nameField(), 'Mine')
    await app.user.click(within(form).getByRole('button', { name: 'Back' }))
    await app.user.click(await screen.findByRole('button', { name: 'Read list' }))
    await screen.findByRole('dialog', { name: 'Review the list' })
    expect(nameField()).toHaveValue('Mine')
  })

  it.each([
    ['the deck limit', 409, 'deck_limit', /delete one to make room/i],
    ['cards the database does not know', 400, 'unknown_cards', /not in the server's card database/i],
    [
      'too many lines for a deck',
      400,
      'invalid_deck',
      /did not accept the deck. A deck has at most 250 lines\./,
    ],
  ] as const)(
    'keeps the review up with %s and lets the user try again',
    async (_what, status, code, words) => {
      let attempts = 0
      const app = await openImport({
        override: {
          create: () => {
            attempts += 1
            return attempts === 1 ? deckError(status, code, 'a deck has at most 250 lines') : undefined
          },
        },
      })
      const form = await review(app)
      await app.user.clear(nameField())
      await app.user.type(nameField(), 'Burn')
      await app.user.click(within(form).getByRole('button', { name: 'Save deck' }))
      expect(await within(form).findByRole('alert')).toHaveTextContent(words)
      expect(nameField()).toHaveValue('Burn')
      await app.user.click(within(form).getByRole('button', { name: 'Save deck' }))
      await waitFor(() => expect(dialog()).toBeNull())
      expect(app.server.created).toHaveLength(2)
    },
  )
})

describe('the check of the list in the review', () => {
  const FIREBALL = lineOf('Fireball', 3, { card: cardHit('Fireball', { support: 'manual' }) })
  const MOUNTAIN = lineOf('Mountain', 20)
  const check = () => document.querySelector<HTMLElement>('[data-slot="import-check"]') as HTMLElement

  it('names the support of the list before it is saved, as the builder bar does', async () => {
    const app = await openImport({ importResult: importResult({ cards: [MOUNTAIN, FIREBALL] }) })
    await review(app)
    await chooseFormat(app, 'modern')
    expect(within(check()).getByText('20 of 23 verified, 3 played by hand')).toBeInTheDocument()
    expect(check()).toHaveAttribute('data-state', 'manual_play')
    const sent = app.server.calls.findLast((call) => call.url === '/api/decks/check')
    expect(JSON.parse(String(sent?.init?.body))).toEqual({
      deck: null,
      format: 'modern',
      cards: [
        { zone: 'main', oracle_id: oracleIdOf('Mountain'), printing_id: null, count: 20 },
        { zone: 'main', oracle_id: oracleIdOf('Fireball'), printing_id: null, count: 3 },
      ],
    })
  })

  it('names what the list breaks in its format as a warning, and still lets it be saved and played', async () => {
    const issue = legalityIssue(
      'A Commander deck has exactly 100 cards with its commanders, this one has 20.',
    )
    const app = await openImport({
      importResult: importResult({ cards: [MOUNTAIN] }),
      report: reportOf([reportCard('Mountain', { count: 20 })], [issue]),
    })
    const form = await review(app)
    expect(check()).toHaveAttribute('data-state', 'verified')
    expect(within(check()).getByText(/^Not legal in Commander/)).toBeInTheDocument()
    expect(
      within(check()).getByText(/exactly 100 cards with its commanders, this one has 20/),
    ).toBeInTheDocument()
    expect(within(check()).getByText('20 of 20 verified')).toBeInTheDocument()
    expect(within(check()).getByText('It can still be taken to a game.')).toBeInTheDocument()
    expect(within(form).getByRole('button', { name: 'Save deck' })).toBeEnabled()
  })

  it('says the deck is checked when it is saved if the check does not answer', async () => {
    const app = await openImport({ override: { check: () => deckError(503, 'decks_unavailable') } })
    const form = await review(app)
    expect(within(check()).getByText('The deck is checked when it is saved.')).toBeInTheDocument()
    expect(within(form).getByRole('button', { name: 'Save deck' })).toBeEnabled()
  })

  it('does not check a list that read no card', async () => {
    const app = await openImport({ importResult: importResult({ cards: [] }) })
    await review(app)
    expect(document.querySelector('[data-slot="import-check"]')).toBeNull()
    expect(requests(app.server.calls)).toEqual(['GET /api/decks', 'POST /api/decks/import'])
  })
})
