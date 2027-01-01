// Goal: at every layout (desktop, short dock, phone on its side, phone upright) a seat's library chip opens the deck list the server told: a public list whole by group with its pictures and copies, a hidden deck's command zone alone with the commander's tokens, a seat without one keeps a plain figure, and at two, four and six seats every player's list is one press from their own place, from the one sign of a pod too low for a row of zones too, where its zones and marks stand beside the cards; the table menu opens the same lists, a card everybody has seen is marked with an eye and in words, and the pure helpers group, count and word them.
import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ListCard, SeatList, SeenCard, TokenPicture } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { PodRoomContext } from './podRoom'
import { SeatPanel } from './SeatPanel'
import {
  listSections,
  listWords,
  mergeSeen,
  seenOf,
  seenWords,
  tokenLabel,
  tokenSource,
  tokenType,
} from './deckLists'

const line = (name: string, group: ListCard['group'], count = 1): ListCard => ({
  name,
  identity: { oracle_id: `o-${name}` },
  count,
  group,
})

const GOBLIN: TokenPicture = {
  name: 'Goblin',
  colors: ['Red'],
  types: ['Creature'],
  subtypes: ['Goblin'],
  power: 1,
  toughness: 1,
}
const TREASURE: TokenPicture = { name: 'Treasure', types: ['Artifact'], subtypes: ['Treasure'] }

const OWN: SeatList = { seat: 0, whole: true, cards: [line('Forest', 'Land', 40)], tokens: [] }
const PUBLIC: SeatList = {
  seat: 1,
  whole: true,
  cards: [
    line('Krenko, Mob Boss', 'Commander'),
    line('Goblin Instigator', 'Creature', 2),
    line('Smothering Tithe', 'Enchantment'),
    line('Mountain', 'Land', 30),
  ],
  tokens: [GOBLIN, TREASURE],
}
const HIDDEN: SeatList = {
  seat: 1,
  whole: false,
  cards: [line('Krenko, Mob Boss', 'Commander')],
  tokens: [GOBLIN],
}

const LAYOUTS = [
  ['desktop', { width: 1600, height: 1000 }],
  ['short dock', { width: 1280, height: 720 }],
  ['phone on its side', { width: 844, height: 390 }],
  ['phone', { width: 390, height: 844 }],
] as const

/** The library chips of seat 1: in its pod, or at the top of its board where a phone draws a tile instead. */
function libraryChips(container: HTMLElement): HTMLElement[] {
  return [
    ...container.querySelectorAll<HTMLElement>(
      '[data-seat="1"] [data-zone="library"], [data-slot="board-zones"] [data-zone="library"]',
    ),
  ]
}

function table(lists: SeatList[], viewport: { width: number; height: number }, seenCards: SeenCard[] = []) {
  return renderTable({
    seats: 2,
    options: { viewport },
    state: (state) => ({ ...state, deckLists: lists, seenCards }),
  })
}

describe('the deck list of a seat', () => {
  it.each(LAYOUTS)('opens a public list whole from the library chip (%s)', async (_, viewport) => {
    const { container, user } = table([OWN, PUBLIC], viewport)
    const chip = must(libraryChips(container).find((element) => element.tagName === 'BUTTON'))
    expect(chip).toHaveAttribute('data-list', 'whole')
    await user.click(chip)
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText(/’s deck$/)).toBeInTheDocument()
    expect(within(dialog).getByText('34 cards, a public list.')).toBeInTheDocument()
    // No card has the focus, whose large picture would lie over the list.
    expect(within(dialog).getByRole('heading', { name: /’s deck$/ })).toHaveFocus()
    const groups = within(dialog)
      .getAllByRole('region')
      .map((region) => region.getAttribute('aria-label'))
    expect(groups).toEqual([
      'Commander (1)',
      'Creatures (2)',
      'Enchantment (1)',
      'Lands (30)',
      expect.stringMatching(/^Tokens .* can make$/),
    ])
    expect(within(dialog).getByRole('listitem', { name: '2 Goblin Instigator' })).toBeInTheDocument()
    const tokens = dialog.querySelectorAll('[data-slot="deck-token-name"]')
    expect([...tokens].map((token) => token.textContent)).toEqual(['Goblin 1/1', 'Treasure'])
  })

  it.each(LAYOUTS.flatMap(([name, viewport]) => [false, true].map((out) => [name, out, viewport] as const)))(
    'warns of an empty library only while its player is in the game (%s, out: %s)',
    (_, out, viewport) => {
      const { container } = renderTable({
        seats: 2,
        options: { viewport },
        state: (state) => ({
          ...state,
          deckLists: [OWN, PUBLIC],
          view:
            state.view === null
              ? null
              : {
                  ...state.view,
                  players: state.view.players.map((player) =>
                    player.seat === 1
                      ? { ...player, library: { ...player.library, count: 0 }, lost: out ? 'Conceded' : null }
                      : player,
                  ),
                },
        }),
      })
      const chips = libraryChips(container)
      expect(chips.length).toBeGreaterThan(0)
      for (const chip of chips) {
        expect(/loses/.test(chip.getAttribute('aria-label') ?? '')).toBe(!out)
        expect(chip.classList.contains('text-destructive')).toBe(!out)
      }
    },
  )

  it.each([
    ['a whole list', [OWN, PUBLIC], 'zones, marks and deck', true],
    ['the public part of a hidden deck', [OWN, HIDDEN], 'zones, marks and deck', true],
    ['nothing to look through', [OWN], 'zones and marks', false],
  ] as const)(
    'opens from the one sign of a low pod, its zones beside it (%s)',
    async (_, lists, words, listed) => {
      const { container, user } = renderTable({
        seats: 2,
        ui: (
          <PodRoomContext value={{ height: 48 }}>
            <SeatPanel seat={1} variant="panel" />
          </PodRoomContext>
        ),
        state: (state) => ({ ...state, deckLists: [...lists] }),
      })
      const sign = must(container.querySelector<HTMLElement>('[data-slot="pod-zones"]'))
      expect(sign.getAttribute('aria-label')).toContain(words)
      await user.click(sign)
      const window = await screen.findByRole('dialog')
      for (const zone of ['hand', 'library', 'graveyard', 'exile'])
        expect(
          window.parentElement?.querySelectorAll(`[data-slot="pod-all"] [data-zone="${zone}"]`),
        ).toHaveLength(1)
      expect(window.querySelectorAll('[data-slot="deck-line"]').length > 0).toBe(listed)
      await user.keyboard('{Escape}')
      expect(screen.queryByRole('dialog')).toBeNull()
      expect(sign).toHaveFocus()
    },
  )

  it.each(LAYOUTS)('shows a hidden deck’s command zone and its tokens alone (%s)', async (_, viewport) => {
    const { container, user } = table([OWN, HIDDEN], viewport)
    const chip = must(libraryChips(container).find((element) => element.tagName === 'BUTTON'))
    expect(chip).toHaveAttribute('data-list', 'public')
    expect(chip).toHaveAccessibleName(/open what is public of .*’s deck/)
    await user.click(chip)
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText(/list is hidden: only the command zone is public\.$/)).toBeInTheDocument()
    expect(dialog.querySelectorAll('[data-slot="deck-line"]')).toHaveLength(1)
    expect(dialog.querySelectorAll('[data-slot="deck-token"]')).toHaveLength(1)
  })

  it.each(LAYOUTS)(
    'keeps a plain library figure for a seat with nothing to look through (%s)',
    (_, viewport) => {
      const { container } = table([OWN], viewport)
      for (const chip of libraryChips(container)) expect(chip.tagName).not.toBe('BUTTON')
      // Only your own list opens; a phone's tile of the opponent keeps its count and draws no chip over the board.
      const buttons = [...container.querySelectorAll('button[data-zone="library"]')]
      expect(buttons.length).toBeGreaterThan(0)
      for (const button of buttons) expect(button.closest('[data-seat]')).toHaveAttribute('data-seat', '0')
    },
  )

  const listOf = (seat: number): SeatList => ({
    ...PUBLIC,
    seat,
    cards: [line('Mountain', 'Land', 31 + seat)],
  })

  it.each(LAYOUTS.flatMap(([name, viewport]) => [2, 4, 6].map((seats) => [name, seats, viewport] as const)))(
    'is one press from every player’s own place (%s, %i seats)',
    async (_, seats, viewport) => {
      const all = Array.from({ length: seats }, (_, seat) => seat)
      const { container, user } = renderTable({
        seats,
        options: { viewport },
        state: (state) => ({ ...state, deckLists: all.map(listOf) }),
      })
      const openers = [...container.querySelectorAll<HTMLElement>('button[data-list]')]
      expect(openers.length).toBeGreaterThanOrEqual(seats)
      const opened = new Set<string>()
      for (const opener of openers) {
        await user.click(opener)
        const dialog = await screen.findByRole('dialog')
        opened.add(
          must(
            within(dialog)
              .getByRole('listitem', { name: /Mountain/ })
              .getAttribute('aria-label'),
          ),
        )
        await user.keyboard('{Escape}')
      }
      expect([...opened].sort()).toEqual(all.map((seat) => `${31 + seat} Mountain`))
    },
  )

  it('opens the lists from the table menu', async () => {
    const { user } = table([OWN, PUBLIC], { width: 1600, height: 1000 })
    await user.click(screen.getByRole('button', { name: 'Table menu' }))
    const decks = await screen.findByRole('group', { name: 'Deck lists' })
    const buttons = within(decks).getAllByRole('button')
    expect(buttons.map((button) => button.textContent)).toEqual([
      'Your deck',
      expect.stringMatching(/’s deck$/),
    ])
    await user.click(must(buttons[1]))
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText('34 cards, a public list.')).toBeInTheDocument()
  })
})

const seen = (seat: number, name: string, count: number): SeenCard => ({
  seat,
  name,
  identity: { oracle_id: `o-${name}` },
  count,
})

describe('the cards everybody has seen', () => {
  it.each(LAYOUTS)('are told from the others in their seat’s list alone (%s)', async (_, viewport) => {
    const marks = [seen(1, 'Mountain', 3), seen(1, 'Smothering Tithe', 1), seen(0, 'Goblin Instigator', 1)]
    const { container, user } = table([OWN, PUBLIC], viewport, marks)
    await user.click(must(libraryChips(container).find((element) => element.tagName === 'BUTTON')))
    const dialog = await screen.findByRole('dialog')
    const names = within(dialog)
      .getAllByRole('listitem')
      .map((item) => item.getAttribute('aria-label'))
    expect(names).toEqual(
      expect.arrayContaining([
        '30 Mountain, 3 of 30 seen',
        'Smothering Tithe, seen',
        '2 Goblin Instigator',
        'Krenko, Mob Boss',
      ]),
    )
    expect(dialog.querySelectorAll('[data-slot="deck-seen"]')).toHaveLength(2)
    expect(dialog).toHaveTextContent('Everybody has seen 4 of these cards this game.')
  })

  it('are no word while there are none', async () => {
    const { container, user } = table([OWN, PUBLIC], { width: 1400, height: 900 })
    await user.click(must(libraryChips(container).find((element) => element.tagName === 'BUTTON')))
    expect(await screen.findByRole('dialog')).not.toHaveTextContent(/seen/)
  })

  it('take each new count in place of the last, and a count of 0 takes the mark back', () => {
    const before = mergeSeen([], [seen(1, 'Mountain', 1), seen(1, 'Shock', 1), seen(0, 'Shock', 2)])
    const after = mergeSeen(before, [seen(1, 'Mountain', 4), seen(1, 'Shock', 0)])
    const [mine, theirs] = [seenOf(after, 0), seenOf(after, 1)]
    expect([mine(line('Shock', 'Instant')), mine(line('Mountain', 'Land'))]).toEqual([2, 0])
    expect([theirs(line('Shock', 'Instant')), theirs(line('Mountain', 'Land'))]).toEqual([0, 4])
    // Another printing of the card is another line.
    expect(theirs({ ...line('Mountain', 'Land'), identity: { oracle_id: 'other' } })).toBe(0)
  })

  it.each([
    [1, 1, 'seen'],
    [1, 4, '1 of 4 seen'],
    [4, 4, '4 of 4 seen'],
  ])('%i of %i read %s', (count, copies, words) => {
    expect(seenWords(count, copies)).toBe(words)
  })
})

describe('deckLists', () => {
  it('groups lines in table order, counting copies for the heading', () => {
    const sections = listSections([
      line('Mountain', 'Land', 2),
      line('Shock', 'Instant'),
      line('Bolt', 'Instant'),
    ])
    expect(sections.map((section) => [section.heading, section.copies])).toEqual([
      ['Instants', 2],
      ['Lands', 2],
    ])
  })

  it.each([
    [OWN, true, '40 cards, the list you play.'],
    [PUBLIC, false, '34 cards, a public list.'],
    [HIDDEN, false, 'Bo’s list is hidden: only the command zone is public.'],
  ])('words a list (%#)', (list, own, words) => {
    expect(listWords(list, 'Bo', own)).toBe(words)
  })

  it.each([
    [GOBLIN, 'Creature — Goblin', 'Goblin 1/1', ['R']],
    [TREASURE, 'Artifact — Treasure', 'Treasure', []],
    [
      { name: 'Jace', supertypes: ['Legendary'], types: ['Planeswalker'] } as TokenPicture,
      'Legendary Planeswalker',
      'Jace',
      [],
    ],
  ])('finds a token by the facts the table uses (%#)', (token, type, label, colors) => {
    expect(tokenType(token)).toBe(type)
    expect(tokenLabel(token)).toBe(label)
    expect(tokenSource(token)).toMatchObject({ kind: 'token', name: token.name, type, colors })
  })
})
