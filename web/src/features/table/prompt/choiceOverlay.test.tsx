// Goal: a choice of cards takes the centre overlay where `wantsOverlay` says so (every choice on a phone or wherever the dock is the home, a long list anywhere): its cards leave the home for an overlay over both boards drawn whole, the home keeps the sentence and the buttons, and an answer closes it; a wide window keeps a short list in the Stack panel; the opening hand stands over the whole table clear of your pod where the main area holds its least row beside the pod margins, else over the opponents and the strip.
import { act, render, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { Viewport } from '../layout'
import { CHOICE_AREAS, PHONE_AREAS, PHONE_CHOICE_AREAS, TABLE_AREAS } from '../layout'
import { GameTable } from '../GameTable'
import { TableOptionsContext } from '../tableOptions'
import { fixtureGame } from '../dev/devGame'
import { must } from '@/test-utils/batches'
import {
  OPENING_ROOM_LEAST_PX,
  OWN_POD_REACH_PX,
  dockInset,
  openingPlace,
  wantsOverlay,
} from './choiceOverlay'
import { OPENING_CARD_LEAST_PX, OPENING_PANEL_PAD_PX } from './openingCard'
import { FILTER_FROM } from './cardsText'

// Nothing has a size here, so every board would seem to show all its cards: some of these targets lie below an edge.
vi.mock('./drawnCards', async (original) => ({
  ...(await original<typeof import('./drawnCards')>()),
  useAllInSight: () => false,
}))

const PHONE: Viewport = { width: 390, height: 844 }
const WIDE: Viewport = { width: 1400, height: 900 }

function table(prompt: string, viewport: Viewport) {
  const game = fixtureGame({ seats: 4, prompt })
  const view = render(
    <GameContext value={game}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  const main = must(view.container.querySelector<HTMLElement>('[data-slot="table-main"]'))
  const host = must(view.container.querySelector<HTMLElement>('[data-slot="choice-host"]'))
  // The decision's home: the dock or the bar while the overlay holds the cards, the Stack panel otherwise.
  const strip = must(view.container.querySelector<HTMLElement>('[data-slot="decision-line"]'))
  return { game, main, host, strip, ...view }
}

describe('wantsOverlay', () => {
  it.each([
    [0, true, false],
    [1, true, true],
    [7, true, true],
    [1, false, false],
    [7, false, false],
    [FILTER_FROM, false, false],
    [FILTER_FROM + 1, false, true],
    [40, false, true],
  ])('a choice of %i cards on a phone (%s) takes the overlay: %s', (count, phone, wants) => {
    expect(wantsOverlay(count, phone)).toBe(wants)
  })
})

describe('dockInset', () => {
  const host = { left: 0, right: 844, top: 32, bottom: 248 }
  it.each([
    ['one grown far over the window in the corner', { left: 556, right: 844, top: 180, bottom: 390 }, 288, 0],
    ['one grown a little over it', { left: 556, right: 844, top: 226, bottom: 390 }, 0, 22],
    ['one that ends under it', { left: 556, right: 844, top: 288, bottom: 390 }, 0, 0],
    ['one that ends at its edge', { left: 556, right: 844, top: 248, bottom: 390 }, 0, 0],
    ['one as wide as the table', { left: 0, right: 844, top: 180, bottom: 390 }, 0, 0],
    ['one that leaves no room for a row of cards', { left: 300, right: 844, top: 180, bottom: 390 }, 0, 0],
  ])(
    'leaves a dock free only where it covers the window, over it where a row of cards fits: %s',
    (_words, dock, right, bottom) => {
      expect(dockInset(host, dock)).toEqual({ right, bottom })
    },
  )

  it('moves the window off the dock on a phone on its side', () => {
    const spy = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: HTMLElement,
    ) {
      const slot = this.dataset['slot']
      if (slot === 'choice-host') return new DOMRect(0, 32, 844, 216)
      if (slot === 'dock-body') return new DOMRect(556, 180, 288, 210)
      return new DOMRect()
    })
    try {
      const { host: shown } = table('targets-many', { width: 844, height: 390 })
      expect(shown.hidden).toBe(false)
      expect(shown.style.paddingRight).toBe('296px')
    } finally {
      spy.mockRestore()
    }
  })
})

describe('openingPlace', () => {
  it.each([
    // [main width, over the whole table]
    [600, false],
    [736, false],
    [960, false],
    [1000, true],
    [1094, true],
    [1600, true],
    [2256, true],
  ])('a main area %i px wide centres the opening hand over the whole table: %s', (width, whole) => {
    const place = openingPlace(width)
    expect(place.rows).toBe(whole ? '2 / 5' : '2 / 4')
    // Over the whole table the panel keeps clear of your pod column on both sides, and its room holds seven least cards.
    expect(place.inset).toBe(whole ? OWN_POD_REACH_PX : 0)
    expect(width - 2 * place.inset).toBeGreaterThanOrEqual(whole ? OPENING_ROOM_LEAST_PX : 0)
  })

  it('leaves room for seven of the least cards in the least room', () => {
    const row = 7 * OPENING_CARD_LEAST_PX + 6 * 8 + OPENING_PANEL_PAD_PX
    expect(row).toBeLessThanOrEqual(OPENING_ROOM_LEAST_PX - 2 * 8)
  })
})

describe('a choice of cards on a phone', () => {
  it('draws the cards in the overlay and keeps the sentence and the buttons in the strip under it', () => {
    const { host, strip, main } = table('cards-graveyard', PHONE)
    expect(host.hidden).toBe(false)
    const overlay = must(host.querySelector<HTMLElement>('[data-slot="choice-overlay"]'))
    expect(overlay.dataset['decision']).toBe('ChooseCards')
    expect(overlay.querySelectorAll('button[data-candidate]').length).toBeGreaterThan(0)
    expect(strip.querySelector('[data-slot="card-choices"]')).toBeNull()
    expect(strip.querySelector('[data-slot="prompt-text"]')).not.toBeNull()
    expect(within(strip).getByRole('button', { name: /Confirm/ })).toBeInTheDocument()
    expect(main.style.gridTemplateAreas).toBe(PHONE_CHOICE_AREAS)
  })

  it('leaves permanents on the board, where the press on the one wanted answers', async () => {
    const { host, strip, game } = table('cards-battlefield', PHONE)
    expect(host.querySelector('button[data-candidate]')).toBeNull()
    expect(strip.querySelector('[data-slot="prompt-text"]')).not.toBeNull()
    const kind = must(game.session.store.getState().pending).decision.kind
    const wanted = 'ChooseCards' in kind ? must(kind.ChooseCards.from[0]) : 0
    await userEvent.setup().click(must(document.querySelector<HTMLElement>(`[data-object-id="${wanted}"]`)))
    expect(game.session.store.getState().pending).toBeNull()
  })
})

describe('the overlay closes', () => {
  it('when the choice is answered, and the strip goes back between the boards', async () => {
    const { host, main, strip, game } = table('cards-graveyard', PHONE)
    const user = userEvent.setup()
    const cards = [...host.querySelectorAll<HTMLElement>('button[data-candidate]')]
    const pending = must(game.session.store.getState().pending)
    const kind = pending.decision.kind
    const need = 'ChooseCards' in kind ? kind.ChooseCards.min : 0
    for (const card of cards.slice(0, need)) await user.click(card)
    await user.click(within(strip).getByRole('button', { name: /Confirm/ }))
    await act(async () => {})
    expect(host.hidden).toBe(true)
    expect(host.childElementCount).toBe(0)
    expect(main.style.gridTemplateAreas).toBe(PHONE_AREAS)
  })
})

describe('a long list in a wide window', () => {
  it('opens the overlay with the search and whole cards, the strip keeping the sentence and its answer', () => {
    const { host, strip, main } = table('cards-many', WIDE)
    expect(host.hidden).toBe(false)
    const overlay = must(host.querySelector<HTMLElement>('[data-slot="choice-overlay"]'))
    expect(overlay.querySelector('input[type="search"], [role="searchbox"], input')).not.toBeNull()
    const cards = [...overlay.querySelectorAll<HTMLElement>('button[data-candidate]')]
    expect(cards.length).toBeGreaterThan(FILTER_FROM)
    for (const card of cards) expect(card.dataset['size']).toBe('normal')
    expect(strip.querySelector('[data-slot="card-choices"]')).toBeNull()
    expect(
      within(strip).getByRole('button', { name: /^(Confirm|Find nothing|\w+ none)$/ }),
    ).toBeInTheDocument()
    expect(main.style.gridTemplateAreas).toBe(CHOICE_AREAS)
  })
})

/** The size of every element's box, for the table's measuring of the overlay; jsdom has no layout. */
class FakeObserver {
  static all = new Set<FakeObserver>()
  readonly callback: ResizeObserverCallback
  constructor(callback: ResizeObserverCallback) {
    this.callback = callback
    FakeObserver.all.add(this)
  }
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {
    FakeObserver.all.delete(this)
  }
}
const box = { width: 0, height: 0 }

/** The long-list panel of a target choice among creatures of all four seats and the four players. */
function targets(viewport: Viewport) {
  const shown = table('targets-many', viewport)
  const overlay = must(shown.host.querySelector<HTMLElement>('[data-slot="choice-overlay"]'))
  const row = must(overlay.querySelector<HTMLElement>('[data-slot="card-row"]'))
  const controllers = (block: Element): (number | undefined)[] =>
    [...block.querySelectorAll<HTMLElement>('button[data-candidate]')].map(
      (card) =>
        shown.game.session.store
          .getState()
          .view?.objects.find((object) => object.id === Number(card.dataset['candidate']))?.controller,
    )
  return { ...shown, overlay, row, controllers }
}

describe('the panel of a long list', () => {
  it('is a compact plaque at most 80% of the room on a desktop window, and the whole room on a phone', () => {
    expect(targets(WIDE).overlay.className).toContain('max-w-[80%]')
    expect(targets(WIDE).overlay.className).toContain('max-h-[80%]')
    expect(targets(PHONE).overlay.className).toContain('max-w-full')
  })

  it('leads with the search, then the players row, then the cards', () => {
    const { overlay, row } = targets(WIDE)
    const search = must(overlay.querySelector('input[type="search"]'))
    const players = must(overlay.querySelector<HTMLElement>('[data-slot="player-targets"]'))
    expect(within(players).getAllByRole('button')).toHaveLength(4)
    expect(search.compareDocumentPosition(players) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(players.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('groups the cards by controller under a label in the seat’s colour, seats in order', () => {
    const { row, controllers } = targets(WIDE)
    const labels = [...row.querySelectorAll<HTMLElement>('[data-slot="card-group-label"]')]
    const seats = labels.map((label) => Number(label.dataset['seat']))
    expect(seats.length).toBeGreaterThan(1)
    expect(seats).toEqual([...seats].sort((a, b) => a - b))
    for (const label of labels) expect(label.style.getPropertyValue('--seat-hue')).not.toBe('')
    const blocks = [...row.querySelectorAll('[data-slot="card-group"]')]
    expect(blocks).toHaveLength(seats.length)
    blocks.forEach((block, at) => {
      expect(new Set(controllers(block))).toEqual(new Set([seats[at]]))
    })
  })

  it('draws no label over a list one player controls', () => {
    const { row } = (() => {
      const shown = table('cards-many', WIDE)
      return { row: must(shown.host.querySelector<HTMLElement>('[data-slot="card-row"]')) }
    })()
    expect(row.querySelector('[data-slot="card-group-label"]')).toBeNull()
  })

  it('still narrows by the search, keeping the size of the panel and dropping the blocks it empties', async () => {
    const { overlay, row } = targets(WIDE)
    const before = row.getAttribute('style')
    const all = row.querySelectorAll('button[data-candidate]').length
    await userEvent.setup().type(must(overlay.querySelector('input[type="search"]')), 'Hill Giant')
    const left = [...row.querySelectorAll<HTMLElement>('button[data-candidate]')]
    expect(left.length).toBeGreaterThan(0)
    expect(left.length).toBeLessThan(all)
    for (const card of left) expect(card.getAttribute('aria-label')).toContain('Hill Giant')
    expect(row.getAttribute('style')).toBe(before)
    expect(row.querySelectorAll('[data-slot="card-group"]').length).toBeLessThan(
      overlay.querySelectorAll('[data-slot="card-group-label"]').length + 1,
    )
  })

  it('keeps the numbered keys and Tab in the order the cards are drawn in the blocks', () => {
    const { row } = targets(WIDE)
    const cards = [...row.querySelectorAll<HTMLElement>('button[data-candidate]')]
    expect(cards.filter((card) => card.tabIndex === 0)).toHaveLength(1)
    expect(cards[0]?.tabIndex).toBe(0)
  })
})

describe('the panel lays out for the room the table measures', () => {
  beforeEach(() => {
    box.width = 0
    box.height = 0
    vi.stubGlobal('ResizeObserver', FakeObserver)
    vi.spyOn(Element.prototype, 'clientWidth', 'get').mockImplementation(() => box.width)
    vi.spyOn(Element.prototype, 'clientHeight', 'get').mockImplementation(() => box.height)
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
    FakeObserver.all.clear()
  })

  it.each([
    [2400, 1100, 160],
    [1000, 700, 120],
  ])('draws cards %i by %i px wide as %i px', (width, height, card) => {
    box.width = width
    box.height = height
    const { row } = targets(WIDE)
    expect(row.dataset['cardWidth']).toBe(String(card))
    expect(row.style.getPropertyValue('--overlay-card-w')).toBe(`${card}px`)
  })

  it('draws smaller cards and scrolls in a lower room', () => {
    box.width = 1500
    box.height = 420
    const { row } = targets(WIDE)
    expect(Number(row.dataset['cardWidth'])).toBeLessThan(150)
    expect(row.dataset['scrolls']).toBe('true')
  })
})

describe('a wide window', () => {
  it('keeps a short choice of cards under the asking card in the Stack panel', () => {
    const { host, strip, main } = table('cards', WIDE)
    expect(host.hidden).toBe(true)
    expect(strip.querySelector('[data-slot="card-choices"]')).not.toBeNull()
    expect(main.style.gridTemplateAreas).toBe(TABLE_AREAS)
  })
})
