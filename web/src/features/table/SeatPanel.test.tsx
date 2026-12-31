// Goal: a seat pod, as a panel for a 168 px column and as one line, names its seat with a dot, shows life as the largest figure, draws mana only while some floats, counts hand, library, graveyard and exile in chips that each have an accessible name, shows the command zone only when it holds a card, carries the turn marks as `data-state`, says plainly when the player is out or which mulligan step they are on, and never draws a placeholder for what the views do not carry.
import { screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { PlayState } from '@/play/store'
import { indexById } from '@/play/view'
import type { LossReason, MulliganStatus, StateView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { card } from '@/test-utils/cards'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { SeatPanel } from './SeatPanel'

/** The fixture state with its view changed by `edit`. */
function edited(edit: (view: StateView) => void): (state: PlayState) => PlayState {
  return (state) => {
    const view = clone(must(state.view))
    edit(view)
    return { ...state, view, objectsById: indexById(view.objects) }
  }
}

type Variant = 'panel' | 'line'
const VARIANTS: Variant[] = ['panel', 'line']

const panel = (name: string): HTMLElement => screen.getByRole('region', { name })
const show = (seat: number, edit: (view: StateView) => void = () => undefined, variant: Variant = 'panel') =>
  renderTable({ seats: 4, ui: <SeatPanel seat={seat} variant={variant} />, state: edited(edit) })
const chip = (root: HTMLElement, name: string): HTMLElement => within(root).getByRole('img', { name })

describe.each(VARIANTS)('the %s pod', (variant) => {
  it('names the seat with a dot, shows life, and counts the four zones in chips with names', () => {
    show(2, undefined, variant)
    const cy = panel('Cy')
    expect(within(cy).getByRole('heading', { name: 'Cy' })).toBeInTheDocument()
    expect(cy.querySelector('[data-slot="seat-dot"]')).toHaveAttribute('aria-hidden', 'true')
    expect(cy.querySelector('[data-slot="life"]')).toHaveTextContent('Life 36')
    expect(chip(cy, 'Hand 7 cards')).toHaveTextContent('7')
    expect(chip(cy, 'Library 46 cards')).toHaveTextContent('46')
    expect(within(cy).getByRole('button', { name: /^Graveyard 5 cards, opens the list/ })).toHaveTextContent(
      '5',
    )
    expect(within(cy).getByRole('button', { name: 'Exile 1 card, opens the list' })).toHaveTextContent('1')
    const zones = variant === 'panel' ? "Cy's graveyard and exile" : "Cy's zones"
    expect(within(cy).getByRole('group', { name: zones })).toBeInTheDocument()
  })

  it('keeps life the largest figure of the pod', () => {
    show(2, undefined, variant)
    const life = must(panel('Cy').querySelector<HTMLElement>('[data-slot="life"]'))
    expect(life).toHaveClass(variant === 'panel' ? 'text-life' : 'text-3xl')
  })

  it('draws no mana pool while nothing floats, and lists each kind held, in words, when it does', () => {
    const { unmount } = show(2, undefined, variant)
    expect(within(panel('Cy')).queryByRole('group', { name: 'Mana pool' })).toBeNull()
    expect(panel('Cy')).not.toHaveTextContent(/pool|empty/i)
    unmount()
    show(
      0,
      (view) => {
        must(view.players[0]).mana = { counts: [1, 0, 0, 3, 0, 2] }
      },
      variant,
    )
    const pool = within(panel('Alice (you)')).getByRole('group', { name: 'Mana pool' })
    expect(pool).toHaveTextContent('1 white')
    expect(pool).toHaveTextContent('3 red')
    expect(pool).toHaveTextContent('2 colorless')
    expect(pool).not.toHaveTextContent('blue')
  })

  it('carries data-seat for the decision layer, marks the viewer, and says nothing for a seat that is not at the table', () => {
    const { unmount } = show(3, undefined, variant)
    expect(panel('Dee')).toHaveAttribute('data-seat', '3')
    expect(panel('Dee')).toHaveAttribute('data-variant', variant)
    unmount()
    const { container, unmount: again } = show(9, undefined, variant)
    expect(container.querySelector('[data-seat]')).toBeNull()
    again()
    show(0, undefined, variant)
    expect(panel('Alice (you)')).toHaveAttribute('data-you', 'true')
    expect(panel('Alice (you)')).toHaveTextContent('you')
  })

  it('falls back to "Seat n" while the server has not named the seat', () => {
    renderTable({
      seats: 4,
      ui: <SeatPanel seat={2} variant={variant} />,
      lookup: { game: null, missing: false, failed: false },
    })
    expect(within(panel('Seat 3')).getByRole('heading', { name: 'Seat 3' })).toBeInTheDocument()
  })

  it.each([
    // Seat 0 holds priority without the turn: its dot says so, with a name of its own, so the words add nothing.
    [0, 'priority', ''],
    [1, 'active', 'Active turn.'],
    [2, undefined, ''],
  ])('marks seat %i with data-state %j, in words for a screen reader', (seat, state, words) => {
    show(seat, undefined, variant)
    const root = document.querySelector<HTMLElement>(`section[data-seat="${seat}"]`)
    expect(root?.getAttribute('data-state') ?? undefined).toBe(state)
    expect(root?.querySelector('p.sr-only')?.textContent ?? '').toBe(words)
  })

  it('lists both marks as tokens when the seat is active and holds priority', () => {
    show(
      1,
      (view) => {
        must(view.priority).holder = 1
      },
      variant,
    )
    const root = panel('Bo')
    expect(root).toHaveAttribute('data-state', 'active priority')
    expect(root).toHaveTextContent('Active turn. Has priority.')
    expect(root.matches('[data-state~="active"][data-state~="priority"]')).toBe(true)
  })

  it('draws no hand, neither the viewer’s cards nor card backs: the dock and the chip say it', () => {
    show(0, undefined, variant)
    expect(within(panel('Alice (you)')).queryByRole('list', { name: "Alice's hand" })).toBeNull()
    expect(panel('Alice (you)').querySelector('[data-slot="hand-backs"]')).toBeNull()
    // The commander of a panel is the only card it draws.
    expect(panel('Alice (you)').querySelectorAll('button[data-object-id]').length).toBeLessThanOrEqual(1)
  })

  it('shows red life of 5 or less', () => {
    show(
      3,
      (view) => {
        must(view.players[3]).life = 4
      },
      variant,
    )
    expect(panel('Dee').querySelector('[data-slot="life"] .text-destructive')).toHaveTextContent('4')
  })

  it.each<[LossReason, string]>([
    ['ZeroLife', 'Eliminated: ran out of life'],
    ['EmptyLibrary', 'Eliminated: had to draw from an empty library'],
    ['Conceded', 'Eliminated: conceded'],
    [{ Format: 'commander damage' }, 'Eliminated: lost: commander damage'],
  ])('says why a player is out: %j', (reason, text) => {
    show(
      2,
      (view) => {
        must(view.players[2]).lost = reason
      },
      variant,
    )
    expect(panel('Cy')).toHaveTextContent(text)
    expect(panel('Cy')).toHaveAttribute('data-eliminated', 'true')
  })

  it('shows no elimination for a player still in', () => {
    show(2, undefined, variant)
    expect(panel('Cy')).not.toHaveAttribute('data-eliminated')
    expect(panel('Cy')).not.toHaveTextContent('Eliminated')
  })

  it.each<[MulliganStatus, number, string]>([
    ['NeedsHand', 0, 'Mulligan: Waiting for a new hand'],
    ['Deciding', 1, 'Mulligan: Deciding whether to keep · 1 mulligan'],
    ['Mulliganing', 0, 'Mulligan: Mulligan taken, waiting for the table'],
    [{ Bottoming: 2 }, 2, 'Mulligan: Putting 2 cards on the bottom · 2 mulligans'],
    ['Kept', 0, 'Mulligan: Kept their hand'],
  ])('shows progress %j during the mulligan stage', (mulligan, mulligans, text) => {
    show(
      1,
      (view) => {
        view.stage = 'Mulligan'
        must(view.players[1]).mulligan = mulligan
        must(view.players[1]).mulligans = mulligans
      },
      variant,
    )
    expect(panel('Bo')).toHaveTextContent(text)
  })

  it.each([
    [1, 'Bo', variant === 'panel'],
    [0, 'Alice (you)', false],
  ])('leaves the line of seat %i to the strip where a low column would cut it', (seat, name, gone) => {
    show(seat, (view) => (view.stage = 'Mulligan'), variant)
    const line = must(panel(name).querySelector('[data-slot="mulligan"]'))
    expect(line.classList.contains('low:sr-only')).toBe(gone)
  })

  it('shows no mulligan line once turns are being played', () => {
    show(
      1,
      (view) => {
        must(view.players[1]).mulligan = 'Deciding'
      },
      variant,
    )
    expect(panel('Bo').querySelector('[data-slot="mulligan"]')).toBeNull()
  })

  it('has the pod of the viewer light up on their own turn, like the banner', () => {
    renderTable({
      fixture: buildFixture({ seats: 4, active: 0, permanents: 2 }),
      ui: <SeatPanel seat={0} variant={variant} />,
    })
    expect(panel('Alice (you)')).toHaveClass('your-turn-cue')
  })
})

describe('the command zone', () => {
  const noCommander = (view: StateView): void => {
    view.format = 'Normal'
    for (const player of view.players) player.command = { count: 0, cards: [] }
  }

  it('names the commander of the panel on a line, with its tax and whether it waits in the zone', () => {
    show(1, (view) => {
      const bo = must(view.players[1])
      bo.commanders = must(bo.commanders).map((one) => ({ ...one, casts: 1, tax: 2 }))
    })
    const line = within(panel('Bo')).getByRole('group', { name: "Bo's commander" })
    const [button, ...rest] = within(line).getAllByRole('button')
    expect(rest).toEqual([])
    expect(button).toHaveTextContent('Atraxa+2')
    expect(button).toHaveAccessibleName(/^Atraxa.*, in the command zone\. .*tax 2 mana/)
  })

  it('shows it in the one-line pod as a chip that opens the list', async () => {
    const { user } = show(1, undefined, 'line')
    const bo = panel('Bo')
    expect(within(bo).queryByRole('list', { name: "Bo's command zone" })).toBeNull()
    await user.click(within(bo).getByRole('button', { name: 'Command zone 1 card, opens the list, Cmdr 1' }))
    const dialog = await screen.findByRole('dialog', { name: /command zone/i })
    await waitFor(() => expect(dialog).toHaveTextContent('Atraxa'))
  })

  it.each<Variant>(VARIANTS)('draws nothing for an empty command zone in the %s pod', (variant) => {
    show(1, noCommander, variant)
    const bo = panel('Bo')
    expect(within(bo).queryByRole('list', { name: "Bo's command zone" })).toBeNull()
    expect(within(bo).queryByRole('button', { name: /^Command zone/ })).toBeNull()
    expect(bo.querySelector('[data-zone="command"]')).toBeNull()
  })

  it.each<[string, (view: StateView) => void]>([
    ['a Commander game', () => undefined],
    ['a game with no commanders', noCommander],
    ['a command zone card in a game not named Commander', (view) => (view.format = 'Normal')],
  ])('never writes a placeholder for commander damage or tax in %s', (_name, edit) => {
    for (const variant of VARIANTS) {
      const { unmount, container } = show(1, edit, variant)
      expect(container.querySelector('[data-slot="commander-stats"]')).toBeNull()
      expect(container.textContent).not.toMatch(/not tracked|commander damage and tax/i)
      unmount()
    }
  })
})

describe('graveyard and exile', () => {
  it('lists every card of the graveyard, most recent first, in a dialog', async () => {
    const { user, store } = show(1)
    const ids = must(must(store.getState().view).players[1]).graveyard.cards ?? []
    await user.click(within(panel('Bo')).getByRole('button', { name: /^Graveyard 5 cards/ }))
    const dialog = await screen.findByRole('dialog', { name: /graveyard/i })
    expect(dialog).toHaveTextContent('5 cards, most recent first.')
    const shown = within(await within(dialog).findByRole('list')).getAllByRole('button')
    expect(shown.map((item) => Number(item.getAttribute('data-object-id')))).toEqual(ids.toReversed())
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it.each<Variant>(VARIANTS)('keeps an empty graveyard as a disabled chip in the %s pod', (variant) => {
    show(
      1,
      (view) => {
        must(view.players[1]).graveyard = { count: 0, cards: [] }
      },
      variant,
    )
    const button = within(panel('Bo')).getByRole('button', { name: /^Graveyard 0 cards/ })
    expect(button).toBeDisabled()
    expect(button).toHaveTextContent(variant === 'line' ? '0' : 'Graveyard 0')
  })

  it('counts only the exiled cards the seat owns', () => {
    renderTable({
      seats: 4,
      ui: (
        <>
          <SeatPanel seat={1} />
          <SeatPanel seat={3} />
        </>
      ),
      state: edited((view) => {
        const extra = [
          card({ id: 7001, owner: 1, zone: 'Exile', permanent: null, name: 'Exiled A' }),
          card({ id: 7002, owner: 1, zone: 'Exile', permanent: null, name: 'Exiled B' }),
          card({ id: 7003, owner: 3, controller: 3, zone: 'Exile', permanent: null, name: 'Exiled C' }),
        ]
        view.objects = [...view.objects, ...extra]
        view.exile = { count: view.exile.count + 3, cards: [...(view.exile.cards ?? []), 7001, 7002, 7003] }
      }),
    })
    expect(within(panel('Bo')).getByRole('button', { name: 'Exile 3 cards, opens the list' })).toBeEnabled()
    expect(within(panel('Dee')).getByRole('button', { name: 'Exile 1 card, opens the list' })).toBeEnabled()
  })

  it('lists the exiled cards of one seat in a dialog, and only those', async () => {
    const { user } = show(1, (view) => {
      view.objects = [
        ...view.objects,
        card({ id: 7001, owner: 1, zone: 'Exile', permanent: null, name: 'Exiled A' }),
        card({ id: 7003, owner: 3, controller: 3, zone: 'Exile', permanent: null, name: 'Exiled C' }),
      ]
      view.exile = { count: view.exile.count + 2, cards: [...(view.exile.cards ?? []), 7001, 7003] }
    })
    await user.click(within(panel('Bo')).getByRole('button', { name: /^Exile 2 cards/ }))
    const dialog = await screen.findByRole('dialog', { name: /exile/i })
    expect(dialog).toHaveTextContent('Exiled A')
    expect(dialog).not.toHaveTextContent('Exiled C')
  })
})

/** The rows of a pod that hold chips: each is one line of whole chips with a count of the rest, never a wrapping one. */
function expectOneLine(row: Element | null): void {
  expect(row).toHaveClass('shrink-0')
  const chips = must(row?.querySelector('[data-slot="pod-chips"]'))
  expect(chips).toHaveClass('whitespace-nowrap')
  expect(chips.className).not.toMatch(/overflow|flex-wrap/)
}

describe('the rows of a line pod', () => {
  it('is three rows of one line each: the name with the life, the zones, the mana', () => {
    show(2, undefined, 'line')
    const cy = panel('Cy')
    expect(cy).toHaveClass('flex-col')
    expect([...cy.children].slice(0, 3).map((row) => row.getAttribute('data-slot'))).toEqual([
      'pod-head',
      'pod-zones',
      'pod-mana',
    ])
    const [head, zones, mana] = [...cy.children]
    expect(head).toHaveClass('h-8', 'shrink-0')
    expect(head).toContainElement(cy.querySelector('h3'))
    expect(head).toContainElement(cy.querySelector('[data-slot="life"]'))
    expect(cy.querySelector('h3')).toHaveClass('truncate')
    expectOneLine(must(zones))
    expectOneLine(must(mana))
    expect(zones).toHaveClass('h-9')
    expect(mana).toHaveClass('h-7')
    expect(zones).toContainElement(within(cy).getByRole('group', { name: "Cy's zones" }))
    expect(must(mana).querySelector('[data-slot="mana-sources"]')).not.toBeNull()
  })

  it('keeps the hand and library beside the life, and the commander damage with the zones', () => {
    show(2, undefined, 'line')
    const cy = panel('Cy')
    const key = within(cy).getByRole('group', { name: "Cy's hand and library" })
    expect(must(cy.querySelector('[data-slot="pod-head"]'))).toContainElement(key)
    expect(within(key).getByRole('img', { name: /^Hand / })).toBeInTheDocument()
    const status = must(cy.querySelector('[data-slot="pod-status"]'))
    expect(status.closest('[data-slot="pod-zones"]')).not.toBeNull()
    expect(status.querySelector('[data-slot="commander-damage"]')).not.toBeNull()
  })

  it('draws floating mana in the mana row, which is there with or without it', () => {
    const empty = show(0, undefined, 'line')
    const before = must(panel('Alice (you)').querySelector('[data-slot="pod-mana"]')).className
    empty.unmount()
    show(
      0,
      (view) => {
        must(view.players[0]).mana = { counts: [0, 0, 0, 1, 0, 0] }
      },
      'line',
    )
    const row = panel('Alice (you)').querySelector<HTMLElement>('[data-slot="pod-mana"]')
    expect(within(must(row)).getByRole('group', { name: 'Mana pool' })).toBeInTheDocument()
    expect(must(row).className).toBe(before)
  })
})

describe('the panel', () => {
  it('keeps a line for the mana the seat can make and one for the mana pool, so nothing moves when a land taps or mana floats', () => {
    show(2)
    const mana = must(panel('Cy').querySelector<HTMLElement>('[data-slot="pod-mana"]'))
    const [sources, pool] = [...mana.children]
    expect(sources).toHaveAttribute('data-slot', 'mana-sources-row')
    expect(sources).toHaveClass('h-6')
    expectOneLine(must(sources))
    expect(pool).toHaveAttribute('data-slot', 'mana-slot')
    expect(pool).toHaveClass('h-6')
    expectOneLine(must(pool))
    // Empty it keeps its height, so mana that floats moves nothing.
    expect(must(pool).textContent).toBe('')
    expect(must(pool).className).not.toContain(':hidden')
  })

  it('gives every row above the piles one height: the name, then the life beside the hand, library and clocks', () => {
    show(0, (view) => {
      const alice = must(view.players[0])
      alice.bank = 1
      alice.turn_time_ms = 125_000
    })
    const [name, life] = [...panel('Alice (you)').children]
    expect(name).toHaveAttribute('data-slot', 'pod-name-row')
    expect(name).toHaveClass('h-6.5', 'shrink-0')
    expect(name).not.toHaveClass('flex-wrap')
    expect(name?.querySelector('h3')).toHaveClass('truncate')
    expect(name?.querySelector('[data-slot="pod-name"]')).toHaveClass('flex-nowrap')
    expect(name?.querySelector('[data-slot="turn-time"], [data-slot="bank-mark"]')).toBeNull()
    expect(life).toHaveAttribute('data-slot', 'pod-life-row')
    expect(life).toHaveClass('h-10', 'shrink-0')
    expect(life?.firstElementChild?.querySelector('[data-slot="life"]')).not.toBeNull()
    const meta = must(life?.querySelector<HTMLElement>('[data-slot="pod-meta"]'))
    expect(meta).toHaveClass('overflow-hidden')
    for (const slot of ['turn-time', 'bank-mark']) {
      expect(meta.querySelector(`[data-slot="${slot}"]`)).not.toBeNull()
    }
    expect(within(meta).getByRole('img', { name: /^Hand / })).toBeInTheDocument()
    expect(within(meta).getByRole('img', { name: /^Library / })).toBeInTheDocument()
  })

  it('leaves the clocks out of the name of a line pod, so the name keeps its room', () => {
    show(
      0,
      (view) => {
        must(view.players[0]).turn_time_ms = 125_000
      },
      'line',
    )
    const pod = panel('Alice (you)')
    const heading = must(within(pod).getByRole('heading', { name: 'Alice' }).parentElement)
    expect(heading.querySelector('[data-slot="turn-time"]')).toBeNull()
    // Beside the hand and the library, so neither row under the name gives its zones' room to it.
    expect(pod.querySelectorAll('[data-slot="turn-time"]')).toHaveLength(1)
    expect(pod.querySelector('[data-slot="pod-mana"] [data-slot="turn-time"]')).toBeNull()
    expect(pod.querySelector('[data-slot="pod-zones"] [data-slot="turn-time"]')).toBeNull()
  })

  it.each(['panel', 'line'] as const)(
    "says the city's blessing in a word: among the marks of a %s, so the name keeps its room",
    (variant) => {
      show(
        0,
        (view) => {
          must(view.players[0]).citys_blessing = true
        },
        variant,
      )
      const name = must(
        panel('Alice (you)').querySelector<HTMLElement>(
          `[data-slot="${variant === 'panel' ? 'pod-marks' : 'pod-status'}"]`,
        ),
      )
      expect(within(name).getByText('Blessing')).toBeInTheDocument()
      expect(within(panel('Alice (you)')).getAllByText('Blessing')).toHaveLength(1)
    },
  )

  it('keeps its marks in one block at its foot, under the piles, gone while there is none', () => {
    show(0)
    const pod = panel('Alice (you)')
    expect(pod).toHaveClass('flex-col', 'min-w-0')
    expect(pod).toHaveAttribute('data-tier', 'full')
    const marks = must(pod.querySelector<HTMLElement>('[data-slot="pod-marks"]'))
    expect(marks.className).toContain(':empty]:hidden')
    expect(pod.lastElementChild).toBe(marks)
    expect(marks.previousElementSibling).toHaveAttribute('data-slot', 'seat-corner')
    expect(marks.querySelectorAll('[data-slot^="commander-"]').length).toBeGreaterThan(1)
  })

  it('leads its marks with the commander damage near its limit, then what binds the seat, then the rest', () => {
    show(0, (view) => {
      const alice = must(view.players[0])
      alice.commander_damage = [
        { commander: 1, name: 'Meren of Clan Nel Toth', damage: 3 },
        { commander: 2, name: 'Atraxa, Praetors’ Voice', damage: 20 },
      ]
      alice.effects = ['CantGainLife']
    })
    const marks = must(panel('Alice (you)').querySelector<HTMLElement>('[data-slot="pod-marks"]'))
    const said = [...marks.querySelectorAll('[data-slot="commander-damage"], [data-effect]')]
    expect(said.slice(0, 3).map((chip) => chip.textContent)).toEqual([
      'Atraxa 20/21',
      'No life gain',
      'Meren 3/21',
    ])
  })

  it.each([
    [40, '40', 'text-life'],
    [137, '137', 'text-life'],
    [-12, '-12', 'text-life'],
    [1042, '1042', 'text-2xl'],
    [12_345, '12345', 'text-xl'],
    [1_000_042, '1M', undefined],
    [-1_234_567, '-1.2M', 'text-xl'],
  ])('writes a life of %i as %s, small enough for its place, and says it whole', (life, text, size) => {
    show(0, (view) => {
      must(view.players[0]).life = life
    })
    const figure = must(panel('Alice (you)').querySelector<HTMLElement>('[data-slot="life"]'))
    expect(figure).toHaveTextContent(text)
    expect(figure).toHaveTextContent(String(life))
    if (size !== undefined) expect(figure).toHaveClass(size)
  })
})
