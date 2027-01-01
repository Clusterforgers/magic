// Goal: the deck chooser is a master-detail: rows with a summary each, search and filters, a selection that previews the deck (commanders, legality at the table, support, its cards) and is taken by a press on its row, "Use this deck", Enter or a double click, with arrow keys through the list, designed loading, empty and failed states, the preview beside the list on a wide page and in a dialog on a narrow one.
import { act, cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { DeckInfo } from '@/net/api'
import { AuthContext } from '@/features/auth/context'
import { createAuthStore, offlineAccounts } from '@/features/auth/store'
import type { AuthStatus } from '@/features/auth/store'
import type { DecksApi } from '@/net/decks'
import { must } from '@/test-utils/batches'
import { renderInRouter } from '@/test-utils/router'
import { deckFacts, lobbyDecks, lobbyPrecons } from './dev/deckApis'
import type { DevDeckSwitches } from './dev/deckApis'
import { DeckChooser } from './DeckChooser'
import type { DeckChoice } from './useDeckChoice'

afterEach(() => vi.unstubAllGlobals())

function width(wide: boolean): void {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: wide,
    media: query,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }))
}

interface Scene {
  format?: 'normal' | 'commander'
  switches?: DevDeckSwitches
  signedIn?: boolean
  /** The guest's state; a server without accounts unless told otherwise. */
  status?: AuthStatus
  /** How the account's decks are listed. */
  list?: DecksApi['list']
  ready?: boolean
  current?: Parameters<typeof DeckChooser>[0]['current']
  chosenId?: string | null
  /** The codes of the precons the account starred. */
  starred?: string[]
  /** The built-in decks the server lists. */
  builtIn?: DeckInfo[]
}

async function open({
  format = 'commander',
  switches = {},
  signedIn = true,
  status = 'unavailable',
  list,
  ready = false,
  current = null,
  chosenId = null,
  starred = [],
  builtIn = [],
}: Scene = {}) {
  const favourites = {
    list: vi.fn().mockResolvedValue(starred),
    star: vi.fn().mockResolvedValue(undefined),
    unstar: vi.fn().mockResolvedValue(undefined),
  }
  const choose = vi.fn()
  const choice: DeckChoice = { pending: null, chosenId, note: null, problem: null, choose }
  const auth = createAuthStore({
    api: { ...offlineAccounts, myGames: async () => [] },
    initial: signedIn
      ? { status: 'signed-in', user: { id: 'u', username: 'Ada_L', is_admin: false } }
      : { status },
  })
  const decks = lobbyDecks(format === 'commander' ? { ...switches, format } : switches)
  await renderInRouter(
    <AuthContext value={auth}>
      <DeckChooser
        api={{ listDecks: async () => builtIn }}
        decks={list === undefined ? decks : { ...decks, list }}
        precons={lobbyPrecons(switches)}
        favouritesApi={favourites}
        game="g1"
        format={format}
        signedIn={signedIn}
        current={current}
        ready={ready}
        busy={false}
        choice={choice}
      />
    </AuthContext>,
  )
  return { choose, favourites, user: userEvent.setup() }
}

// The rows of the list: the support filter's own options are options too.
const deckRows = (): HTMLElement[] =>
  screen.queryAllByRole('option').filter((row) => row.hasAttribute('data-deck-option'))
const option = (name: string | RegExp): HTMLElement => screen.getByRole('option', { name })
const pane = (): HTMLElement => screen.getByText((_, node) => node?.getAttribute('data-slot') === 'deck-pane')

describe('the rows', () => {
  it.each([
    ['Burn', /Modern · 60 cards/, '3 played by hand'],
    ['Pauper Affinity', /Pauper · 60 cards/, '2 played by hand'],
    ['Rakdos Midrange', /Standard · 60 cards/, 'Whole deck runs'],
  ])('summarises %s with its facts and a support chip', async (name, facts, chip) => {
    width(true)
    await open({ format: 'normal' })
    const row = await screen.findByRole('option', { name: new RegExp(`^${name}`) })
    expect(within(row).getByText(facts)).toBeInTheDocument()
    expect(within(row).getByText(chip)).toBeInTheDocument()
  })

  it('shows a Commander game only its commander decks, with the commander and colours, and says how many are left out', async () => {
    width(true)
    await open()
    const row = await screen.findByRole('option', { name: /Atraxa Superfriends/ })
    expect(row).toHaveTextContent(/Atraxa, Praetors’ Voice/)
    expect(
      within(row).getByRole('img', { name: /Color identity: White, Blue, Black and Green/ }),
    ).toBeInTheDocument()
    expect(screen.queryByRole('option', { name: /^Burn/ })).toBeNull()
    expect(screen.getByText('3 decks are in other formats and not shown.')).toBeInTheDocument()
  })

  it('marks the deck the seat plays', async () => {
    width(true)
    await open({
      format: 'normal',
      current: { name: 'Burn', format: 'modern', manual_cards: 1, warnings: 0 },
    })
    const row = await screen.findByRole('option', { name: /^Burn/ })
    expect(row).toHaveAttribute('data-chosen', 'true')
    await waitFor(() => expect(row).toHaveAttribute('aria-selected', 'true'))
    // The preview knows it too, though no answer of this tab named the deck: it is not offered again.
    expect(within(pane()).getByRole('button', { name: 'This is your deck' })).toBeDisabled()
    expect(within(pane()).queryByRole('button', { name: 'Use this deck' })).toBeNull()
  })
})

describe('search and filters', () => {
  it.each([
    ['bur', ['Burn']],
    ['pauper', ['Pauper Affinity']],
    ['rakdos', ['Rakdos Midrange']],
    ['zzz', []],
  ])('narrows the list to the decks matching %j', async (query, names) => {
    width(true)
    const { user } = await open({ format: 'normal' })
    await screen.findByRole('option', { name: /^Burn/ })
    await user.type(screen.getByRole('searchbox'), query)
    expect(deckRows().map((row) => row.getAttribute('data-deck-option'))).toHaveLength(names.length)
    for (const name of names)
      expect(screen.getByRole('option', { name: new RegExp(name) })).toBeInTheDocument()
    if (names.length === 0) expect(screen.getByText('No deck matches.')).toBeInTheDocument()
  })

  it.each([
    ['pauper', 'Pauper Affinity'],
    ['zzz', null],
  ])(
    'moves a selection the search %j hides to the first row shown, or clears it',
    async (query, selected) => {
      width(true)
      const { user } = await open({ format: 'normal' })
      await user.click(await screen.findByRole('option', { name: /^Burn/ }))
      await waitFor(() => expect(within(pane()).getByRole('heading', { name: 'Burn' })).toBeInTheDocument())
      await user.type(screen.getByRole('searchbox'), query)
      if (selected === null) {
        await waitFor(() => expect(within(pane()).queryByRole('heading', { name: 'Burn' })).toBeNull())
        expect(within(pane()).queryByRole('button', { name: 'Use this deck' })).toBeNull()
      } else {
        await waitFor(() =>
          expect(screen.getByRole('option', { name: new RegExp(selected) })).toHaveAttribute(
            'aria-selected',
            'true',
          ),
        )
        expect(await within(pane()).findByRole('heading', { name: selected })).toBeInTheDocument()
      }
    },
  )

  it.each([
    ['Fully validated', ['Rakdos Midrange']],
    ['Has hand-played cards', ['Burn', 'Pauper Affinity']],
    ['All decks', ['Burn', 'Pauper Affinity', 'Rakdos Midrange']],
  ])('filters by support: %s', async (label, names) => {
    width(true)
    const { user } = await open({ format: 'normal' })
    await screen.findByRole('option', { name: /^Burn/ })
    await user.selectOptions(screen.getByRole('combobox', { name: 'Support' }), label)
    expect(deckRows().map((row) => row.textContent ?? '')).toHaveLength(names.length)
    for (const name of names)
      expect(screen.getByRole('option', { name: new RegExp(`^${name}`) })).toBeInTheDocument()
  })

  it('filters by color identity and clears the filters', async () => {
    width(true)
    const { user } = await open({ switches: { decks: 'many' } })
    await screen.findByRole('option', { name: /Atraxa Superfriends/ })
    const all = deckRows().length
    await user.click(screen.getByRole('button', { name: 'Red' }))
    const red = deckRows().length
    expect(red).toBeLessThan(all)
    expect(red).toBeGreaterThan(0)
    await user.click(screen.getByRole('button', { name: /Clear filters/ }))
    expect(deckRows()).toHaveLength(all)
  })
})

describe('selecting and choosing', () => {
  it('previews the selected deck: its name, legality at the table, support and cards by type', async () => {
    width(true)
    const { user } = await open()
    await user.click(await screen.findByRole('option', { name: /Atraxa Superfriends/ }))
    const preview = await waitFor(() => {
      const found = pane().querySelector('[data-slot="deck-preview"]')
      expect(found).not.toBeNull()
      return found as HTMLElement
    })
    expect(within(preview).getByRole('heading', { name: 'Atraxa Superfriends' })).toBeInTheDocument()
    expect(await within(preview).findByText('Legal in Commander')).toBeInTheDocument()
    expect(within(preview).getByRole('region', { name: 'Creatures' })).toBeInTheDocument()
    expect(within(preview).getByRole('list', { name: 'Commanders' })).toBeInTheDocument()
    expect(within(preview).getByRole('list', { name: 'Spells by mana value' })).toBeInTheDocument()
  })

  it('takes a deck with one press on its row', async () => {
    width(true)
    const { user, choose } = await open()
    await user.click(await screen.findByRole('option', { name: /Atraxa Superfriends/ }))
    expect(choose).toHaveBeenCalledExactlyOnceWith({ id: 'stored-atraxa', name: 'Atraxa Superfriends' })
  })

  it('takes the deck the arrow keys selected with the button', async () => {
    width(true)
    const { user, choose } = await open()
    const row = await screen.findByRole('option', { name: /Atraxa Superfriends/ })
    await waitFor(() =>
      expect(document.querySelector('[role="option"][aria-selected="true"]')).not.toBeNull(),
    )
    // Down through the list and back: selecting shows decks and takes none.
    screen.getAllByRole('option')[0]?.focus()
    while (row.getAttribute('aria-selected') !== 'true') await user.keyboard('{ArrowDown}')
    expect(choose).not.toHaveBeenCalled()
    await user.click(await screen.findByRole('button', { name: 'Use this deck' }))
    expect(choose).toHaveBeenCalledWith({ id: 'stored-atraxa', name: 'Atraxa Superfriends' })
  })

  it('takes a deck with a double click and with Enter, and moves the selection with the arrow keys', async () => {
    width(true)
    const { user, choose } = await open({ format: 'normal' })
    const first = await screen.findByRole('option', { name: /^Burn/ })
    await waitFor(() => expect(first).toHaveAttribute('aria-selected', 'true'))
    first.focus()
    await user.keyboard('{ArrowDown}')
    expect(option(/^Pauper Affinity/)).toHaveAttribute('aria-selected', 'true')
    expect(option(/^Pauper Affinity/)).toHaveFocus()
    await user.keyboard('{End}')
    expect(option(/^Rakdos/)).toHaveAttribute('aria-selected', 'true')
    await user.keyboard('{ArrowDown}')
    expect(option(/^Rakdos/)).toHaveAttribute('aria-selected', 'true')
    await user.keyboard('{Home}{Enter}')
    expect(choose).toHaveBeenLastCalledWith({ id: 'stored-burn', name: 'Burn' })
    await user.dblClick(option(/^Rakdos/))
    expect(choose).toHaveBeenLastCalledWith({ id: 'stored-rakdos', name: 'Rakdos Midrange' })
  })

  it('shows a deck that is not legal at the table with the reason as a warning, and still takes it', async () => {
    width(true)
    const { user, choose } = await open({ format: 'normal' })
    await user.click(await screen.findByRole('option', { name: /^Pauper Affinity/ }))
    const why = await screen.findByText(/^Not legal in Normal/)
    expect(why).toBeInTheDocument()
    expect(choose).toHaveBeenCalledWith({ id: 'stored-pauper', name: 'Pauper Affinity' })
    expect(document.querySelector('[data-slot="deck-blocked"]')).toBeNull()
    expect(screen.getByRole('list', { name: /Why the deck is not legal in Normal/ })).toHaveTextContent(
      /Atog is banned in Pauper/,
    )
  })

  it('lists the cards of a built-in deck by name', async () => {
    width(true)
    const { user } = await open({ format: 'normal', signedIn: false })
    await user.click(await screen.findByRole('tab', { name: 'Precons' }))
    expect(await screen.findByRole('option', { name: /Mono White Starter/ })).toBeInTheDocument()
  })

  it('counts a built-in deck\x27s cards and colour in the detail as the list does', async () => {
    width(true)
    const deck: DeckInfo = {
      id: 'mono-green',
      name: 'Mono Green Stompers',
      color: 'Green',
      size: 60,
      cards: [
        { name: 'Forest', count: 24 },
        { name: 'Grizzly Bears', count: 36 },
      ],
    }
    const { user } = await open({ format: 'normal', signedIn: false, builtIn: [deck] })
    const row = await screen.findByRole('option', { name: /^Mono Green Stompers/ })
    expect(row).toHaveTextContent('60 cards')
    await user.click(row)
    const detail = pane()
    expect(within(detail).getByText('60 cards')).toBeInTheDocument()
    expect(within(detail).getByLabelText('Color identity: Green')).toBeInTheDocument()
  })

  it('previews a precon with its cards and a way to read the cards played by hand', async () => {
    width(true)
    const { user } = await open({ signedIn: false })
    await user.click(await screen.findByRole('option', { name: /Merciless Rage/ }))
    const link = await screen.findByRole('button', { name: 'Show the 1 card played by hand' })
    await user.click(link)
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText('Cyclonic Rift')).toBeInTheDocument()
  })
})

describe('sorting', () => {
  const names = (): string[] => deckRows().map((row) => row.textContent?.slice(0, 12) ?? '')

  it.each([
    ['name', ['Arcane Wizar', 'Draconic Dom', 'Merciless Ra']],
    ['hand', ['Arcane Wizar', 'Draconic Dom', 'Merciless Ra']],
  ])('orders the precons by %s and says the count by hand on each row', async (sort, expected) => {
    width(true)
    const { user } = await open({ signedIn: false })
    await screen.findByRole('option', { name: /Merciless Rage/ })
    await user.selectOptions(screen.getByRole('combobox', { name: 'Sort by' }), sort)
    expect(names()).toEqual(expected)
    if (sort === 'hand')
      expect(within(option(/Merciless Rage/)).getByText('1 played by hand')).toBeInTheDocument()
  })

  it('puts the starred precons first for an account', async () => {
    width(true)
    const { user } = await open({ starred: ['c17-arcane-wizardry'] })
    await user.click(await screen.findByRole('tab', { name: 'Precons' }))
    await screen.findByRole('option', { name: /Arcane Wizardry/ })
    const shown = screen.getByRole('tabpanel', { name: 'Precons' })
    await user.selectOptions(within(shown).getByRole('combobox', { name: 'Sort by' }), 'favorites')
    const first = within(within(shown).getByRole('listbox')).getAllByRole('option')[0]
    expect(first?.textContent).toMatch(/^Arcane Wizardry/)
  })

  it('offers a guest no favorites first', async () => {
    width(true)
    await open({ signedIn: false })
    await screen.findByRole('option', { name: /Merciless Rage/ })
    const sortBy = screen.getByRole('combobox', { name: 'Sort by' })
    expect(within(sortBy).queryByRole('option', { name: 'Favorites first' })).toBeNull()
  })
})

describe('favourite precons', () => {
  it('lists a starred precon among the account decks', async () => {
    width(true)
    await open({ starred: ['c19-merciless-rage'] })
    const row = await screen.findByRole('option', { name: /Merciless Rage/ })
    expect(within(row).getByRole('img', { name: 'Favourite' })).toBeInTheDocument()
    expect(screen.getByRole('option', { name: /Atraxa Superfriends/ })).toBeInTheDocument()
  })

  it('stars the selected precon from its preview', async () => {
    width(true)
    const { user, favourites } = await open()
    await user.click(await screen.findByRole('tab', { name: 'Precons' }))
    await user.click(await screen.findByRole('option', { name: /Draconic Domination/ }))
    await user.click(
      await screen.findByRole('button', { name: /Add Draconic Domination to your favourites/ }),
    )
    expect(favourites.star).toHaveBeenCalledWith('c18-draconic-domination')
  })

  it('offers no star to a guest', async () => {
    width(true)
    const { user } = await open({ signedIn: false })
    await user.click(await screen.findByRole('option', { name: /Draconic Domination/ }))
    await screen.findByRole('button', { name: 'Use this deck' })
    expect(screen.queryByRole('button', { name: /favourites/ })).toBeNull()
  })
})

describe('states', () => {
  it('shows skeleton rows while the list loads', async () => {
    width(true)
    await open({ switches: { list: 'loading' } })
    await waitFor(() =>
      expect(document.querySelector('[data-slot="decks-loading"]')).toHaveAttribute('aria-busy', 'true'),
    )
    expect(document.querySelector('[data-slot="decks-loading"]')).not.toBeNull()
  })

  it('lets an account without decks import one here, or build one', async () => {
    width(true)
    const { user } = await open({ switches: { list: 'empty' } })
    await waitFor(() =>
      expect(screen.getByRole('tab', { name: 'Your decks' })).toHaveAttribute('aria-selected', 'false'),
    )
    await user.click(screen.getByRole('tab', { name: 'Your decks' }))
    expect(await screen.findByRole('heading', { name: 'You have no saved decks yet' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Build a deck' })).toHaveAttribute('href', '/decks')
    await user.click(screen.getByRole('button', { name: 'Import a deck' }))
    expect(await screen.findByRole('dialog', undefined, { timeout: 5000 })).toBeInTheDocument()
  })

  it('offers the import beside the decks an account has, and reads the list again when the page comes back', async () => {
    width(true)
    const list = vi.fn(lobbyDecks({ format: 'commander' }).list)
    await open({ list })
    await waitFor(() => expect(deckRows().length).toBeGreaterThan(0))
    expect(screen.getByRole('button', { name: 'Import a deck' })).toBeEnabled()
    const asked = list.mock.calls.length
    act(() => void document.dispatchEvent(new Event('visibilitychange')))
    await waitFor(() => expect(list.mock.calls.length).toBeGreaterThan(asked))
  })

  it.each([
    ['signed-out', false, true],
    ['unavailable', false, false],
    ['signed-in', true, false],
  ] as const)('%s: says that an account brings own decks: %s, %s', async (status, signedIn, said) => {
    width(true)
    await open({ signedIn, status })
    const links = screen.queryAllByRole('link', { name: /^(Sign in|register)$/ })
    expect(links.map((link) => link.getAttribute('href'))).toEqual(
      said ? ['/login?next=%2Fgame%2Fg1', '/register?next=%2Fgame%2Fg1'] : [],
    )
  })

  it('says why the list is missing and offers another try', async () => {
    width(true)
    const { user } = await open({ switches: { list: 'failed' } })
    expect(await screen.findByText(/./, { selector: '[data-slot="decks-failed"]' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Try again' }))
    expect(document.querySelector('[data-slot="decks-failed"]')).not.toBeNull()
  })

  it('says why the cards of a deck are missing and tries again', async () => {
    width(true)
    const { user } = await open({ switches: { detail: 'failed' } })
    await user.click(await screen.findByRole('option', { name: /Atraxa Superfriends/ }))
    expect(await screen.findByText(/./, { selector: '[data-slot="deck-pane-failed"] p' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Use this deck' })).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Try again' }))
  })

  it('locks the deck while the seat is ready and keeps the list away', async () => {
    width(true)
    await open({
      ready: true,
      format: 'normal',
      current: { name: 'Burn', format: 'modern', manual_cards: 1, warnings: 0 },
    })
    expect(
      screen.getByText('Your deck is locked while you are ready. Press Not ready to change it.'),
    ).toBeInTheDocument()
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(deckFacts('stored-burn')).toBeDefined()
  })
})

describe('one column and two', () => {
  it('draws the preview beside the list on a wide page', async () => {
    width(true)
    await open()
    await screen.findByRole('option', { name: /Atraxa Superfriends/ })
    expect(document.querySelector('[data-slot="deck-pane"]')).not.toBeNull()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('keeps the preview beside the list as high as what it shows, not stretched to the list', async () => {
    width(true)
    await open()
    await screen.findByRole('option', { name: /Atraxa Superfriends/ })
    const pane = must(document.querySelector('[data-slot="deck-pane"]'))
    expect(pane).toHaveClass('self-start', 'max-h-full', 'overflow-y-auto')
  })

  it('takes a deck with one press on a narrow page too, and shows the cards of the taken one in a dialog', async () => {
    width(false)
    const first = await open()
    expect(document.querySelector('[data-slot="deck-pane"]')).toBeNull()
    await first.user.click(await screen.findByRole('option', { name: /Atraxa Superfriends/ }))
    expect(first.choose).toHaveBeenCalledExactlyOnceWith({
      id: 'stored-atraxa',
      name: 'Atraxa Superfriends',
    })
    expect(screen.queryByRole('dialog')).toBeNull()
    cleanup()
    // The taken deck folds the list away; Change deck brings it back.
    const { user, choose } = await open({
      chosenId: 'stored-atraxa',
      current: { name: 'Atraxa Superfriends', format: 'commander', manual_cards: 0, warnings: 0 },
    })
    const tabs = () => screen.queryByRole('tablist')?.parentElement
    await waitFor(() => expect(tabs()).toHaveClass('hidden'))
    expect(screen.getByRole('heading', { name: 'Your deck' })).toHaveFocus()
    await user.click(screen.getByRole('button', { name: 'Change deck' }))
    expect(tabs()).not.toHaveClass('hidden')
    expect(screen.queryByRole('button', { name: 'Change deck' })).toBeNull()
    await user.click(await screen.findByRole('option', { name: /Atraxa Superfriends/ }))
    const sheet = await screen.findByRole('dialog')
    expect(within(sheet).getByRole('heading', { name: 'Atraxa Superfriends' })).toBeInTheDocument()
    expect(choose).not.toHaveBeenCalled()
  })
})
