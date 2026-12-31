// Goal: a tile keeps the hand first, names the effect that hinders its seat most, tells an empty pile only in its name, leaves piles to the chips under it and its figures to the pod under it; a seat tile of the focus strip is two lines high and says a seat's name with its dot, its life as the largest figure, and chips for hand, library, graveyard, exile, and the command zone when it holds a card, each with an accessible name that the tile's own name repeats in words; it carries the turn marks as `data-state`, marks an elimination in words, draws mana only while some floats, and shows that seat's board when pressed.
import { screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { SeatTile } from './SeatTile'
import { CombatProviders } from './combat/CombatProviders'
import type { PlayState } from '@/play/store'
import type { StateView } from '@/protocol/generated'

const tile = (seat: number): HTMLElement =>
  must(document.querySelector<HTMLElement>(`[data-tile-seat="${seat}"]`))

function edited(edit: (view: StateView) => void): (state: PlayState) => PlayState {
  return (state) => {
    const view = clone(must(state.view))
    edit(view)
    return { ...state, view }
  }
}

function show(
  seat: number,
  focused = false,
  onFocusSeat = vi.fn(),
  edit: (view: StateView) => void = () => undefined,
) {
  const table = renderTable({
    fixture: buildFixture({ seats: 5, permanents: 6 }),
    ui: (
      <CombatProviders>
        <SeatTile seat={seat} focused={focused} onFocusSeat={onFocusSeat} />
      </CombatProviders>
    ),
    state: edited(edit),
  })
  return { ...table, onFocusSeat }
}

describe('the tile', () => {
  it('has the dot, name and life on one line and the chips on the next', () => {
    show(2)
    const lines = [...tile(2).children]
    expect(lines).toHaveLength(2)
    expect(lines[0]).toHaveTextContent('Cy')
    expect(lines[0]?.querySelector('[data-slot="seat-dot"]')).toHaveAttribute('aria-hidden', 'true')
    expect(lines[0]?.querySelector('[data-slot="life"]')).toHaveTextContent('36')
    expect(lines[0]?.querySelector('[data-slot="life"]')).toHaveClass('text-xl')
    expect(lines[1]).toBeTruthy()
  })

  it.each([
    ['Hand 7 cards', '7'],
    ['Library 46 cards', '46'],
    ['Graveyard 5 cards', '5'],
    ['Exile 1 card', '1'],
  ])('shows the chip "%s" with its count', (name, count) => {
    show(2)
    const chip = within(tile(2)).getByRole('img', { name })
    expect(chip).toHaveTextContent(count)
    expect(chip.closest('[data-slot="tile-figures"]')).not.toBeNull()
  })

  it('draws the command zone chip only once the zone holds a card', () => {
    show(1)
    expect(within(tile(1)).getByRole('img', { name: 'Command zone 1 card' })).toHaveTextContent('1')
    document.body.innerHTML = ''
    show(1, false, vi.fn(), (view) => {
      must(view.players[1]).command = { count: 0, cards: [] }
    })
    expect(within(tile(1)).queryByRole('img', { name: /^Command zone/ })).toBeNull()
  })

  it('fills its cell, so the strip sets its height', () => {
    show(2)
    expect(tile(2)).toHaveClass('h-full', 'min-w-44', 'flex-1')
  })

  it('writes everything it shows in its name', () => {
    show(1, true)
    expect(tile(1)).toHaveAccessibleName(
      "Show Bo's board. Life 38, 6 cards in hand, 47 in library, 5 in graveyard, 1 in exile, 1 in the command zone, Atraxa, Praetors’ Voice: cast 2 times from the command zone, tax 4 mana, 6 of 21 commander damage from Tymna the Weaver, active turn, shown now",
    )
  })

  it.each([
    [1, 'active', 'active turn'],
    [0, 'priority', 'has priority'],
  ])('marks seat %i with data-state %s and says so in its name, with no badge', (seat, state, words) => {
    show(seat)
    expect(tile(seat)).toHaveAttribute('data-state', state)
    expect(tile(seat)).toHaveAccessibleName(expect.stringContaining(words))
    expect(tile(seat)).not.toHaveTextContent(/Active turn|Priority/)
  })

  it('lists both marks as tokens, and none for a seat that has neither', () => {
    show(1, false, vi.fn(), (view) => {
      must(view.priority).holder = 1
    })
    expect(tile(1)).toHaveAttribute('data-state', 'active priority')
    document.body.innerHTML = ''
    show(3)
    expect(tile(3)).not.toHaveAttribute('data-state')
  })

  it('draws mana only while some floats', () => {
    show(2)
    expect(within(tile(2)).queryByRole('group', { name: 'Mana pool' })).toBeNull()
    document.body.innerHTML = ''
    show(2, false, vi.fn(), (view) => {
      must(view.players[2]).mana = { counts: [0, 2, 0, 0, 0, 0] }
    })
    expect(within(tile(2)).getByRole('group', { name: 'Mana pool' })).toHaveTextContent('2 blue')
  })

  it('writes no placeholder text', () => {
    show(2)
    expect(tile(2).textContent).not.toMatch(/not tracked|commander damage|n\/a|empty/i)
  })

  it('marks an eliminated seat in words, in its name and by the red edge', () => {
    const table = renderTable({
      fixture: buildFixture({ seats: 5, permanents: 2 }),
      ui: <SeatTile seat={3} focused={false} onFocusSeat={() => undefined} />,
      state: (state) => {
        const view = clone(must(state.view))
        must(view.players[3]).lost = 'ZeroLife'
        return { ...state, view }
      },
    })
    expect(table.container).toBeTruthy()
    expect(tile(3)).toHaveTextContent(/Out.*ran out of life/)
    expect(tile(3)).not.toHaveTextContent('40')
    expect(tile(3)).toHaveClass('border-destructive')
    expect(tile(3)).toHaveAccessibleName(expect.stringContaining('eliminated'))
  })

  it('says it is shown, and is the current item of the strip, while its board is the large one', () => {
    show(2, true)
    expect(tile(2)).toHaveAttribute('aria-current', 'true')
    expect(tile(2)).toHaveAccessibleName(expect.stringContaining('shown now'))
    expect(tile(2)).toHaveClass('ring-primary')
  })

  it('asks for its seat when pressed, with the mouse or the keyboard, and holds no button of its own', async () => {
    const { user, onFocusSeat } = show(4)
    await user.click(tile(4))
    expect(onFocusSeat).toHaveBeenCalledWith(4)
    await user.keyboard('{Enter}')
    expect(onFocusSeat).toHaveBeenCalledTimes(2)
    expect(within(document.body).getAllByRole('button')).toHaveLength(1)
    expect(screen.getByRole('button')).toBe(tile(4))
  })

  it.each([
    ['damage', 3, 20, 17, '→ 17'],
    ['a lifelink gain', 0, 20, 23, '→ 23'],
  ])(
    'shows the life chip of a seat with %s under a combat forecast',
    (_name, damage, life, life_after, text) => {
      show(2, false, vi.fn(), (view) => {
        view.combat_forecast = {
          attackers: [],
          creatures: [],
          players: [{ player: 2, damage, life, life_after, lethal: false }],
        }
      })
      const chip = within(tile(2)).getByRole('img', { name: `Life would go from ${life} to ${life_after}` })
      expect(chip).toHaveTextContent(text)
    },
  )

  it('shows no life chip for a seat the forecast does not list', () => {
    show(2)
    expect(tile(2).querySelector('[data-slot="life-forecast"]')).toBeNull()
  })
})

describe('what a tile leaves out', () => {
  const zones = (seat: number): (string | null)[] =>
    [...tile(seat).querySelectorAll('[data-slot="tile-figures"] [data-zone]')].map((chip) =>
      chip.getAttribute('data-zone'),
    )
  const beside = (props: { zonesBelow?: boolean; podBelow?: boolean }) =>
    renderTable({
      fixture: buildFixture({ seats: 5, permanents: 6 }),
      ui: (
        <CombatProviders>
          <SeatTile seat={1} focused onFocusSeat={vi.fn()} {...props} />
        </CombatProviders>
      ),
    })

  it('counts the piles in its name alone while their chips stand under it', () => {
    beside({ zonesBelow: true })
    expect(zones(1)).toEqual(expect.arrayContaining(['hand', 'library']))
    for (const zone of ['graveyard', 'exile', 'command']) expect(zones(1)).not.toContain(zone)
    expect(tile(1)).toHaveAccessibleName(/in graveyard.*in exile/)
  })

  it('leaves the hand and the library to their chips beside it where the viewer may open them, a low library never', () => {
    const chipsOf = (count: number, open: boolean): (string | null)[] => {
      const table = renderTable({
        fixture: buildFixture({ seats: 5, permanents: 6 }),
        state: (state) => {
          const view = must(state.view)
          const cards = view.objects.slice(0, 2).map((object) => object.id)
          const players = view.players.map((player) =>
            player.seat === 1
              ? {
                  ...player,
                  library: { ...player.library, count },
                  hand: open ? { count: cards.length, cards } : player.hand,
                }
              : player,
          )
          return { ...state, view: { ...view, players } }
        },
        ui: (
          <CombatProviders>
            <SeatTile seat={1} focused onFocusSeat={vi.fn()} zonesBelow zonesBeside />
          </CombatProviders>
        ),
      })
      const shown = zones(1)
      table.unmount()
      return shown
    }
    expect(chipsOf(40, false)).toContain('hand')
    expect(chipsOf(40, true)).not.toContain('hand')
    expect(chipsOf(1, true)).toContain('library')
  })

  it('says its seat is shown below where the pod under it has the figures, and keeps its name whole', () => {
    beside({ podBelow: true })
    expect(zones(1)).toEqual([])
    expect(tile(1).querySelector('[data-slot="tile-row"]')).toHaveTextContent('Shown below')
    expect(tile(1)).toHaveAccessibleName(/cards in hand.*in library.*in graveyard/)
    expect(tile(1).querySelector('[data-slot="life"]')).toHaveTextContent('38')
  })

  it.each([
    ['one commander alone keeps its name', 20, 0, ['commander-damage']],
    ['beside deadly poison its figure may stand alone', 20, 9, ['commander-damage', 'player-counter']],
    ['poison alone', 0, 9, ['player-counter']],
  ])('puts every near death before the hand: %s', (_, damage, poison, kinds) => {
    show(2, false, vi.fn(), (view) => {
      const player = must(view.players[2])
      player.commander_damage =
        damage === 0 ? [] : [{ commander: must(view.objects[0]).id, damage, name: 'Atraxa' }]
      player.commander_lethal = 21
      player.counters = poison === 0 ? [] : [['poison', poison]]
    })
    const chips = [
      ...tile(2).querySelectorAll<HTMLElement>('[data-slot="tile-figures"] :is([data-level], [data-zone])'),
    ]
    const slots = chips.map((chip) => chip.dataset['slot'] ?? '')
    const hand = chips.findIndex((chip) => chip.dataset['zone'] === 'hand')
    expect(slots.slice(0, hand)).toEqual(kinds)
    expect(chips[0]?.dataset['terse']).toBe(kinds.length > 1 ? '' : undefined)
  })

  it.each([
    [2, 'library'],
    [40, 'hand'],
  ])('puts first what may end the game: with %i cards in the library the %s', (count, first) => {
    show(2, false, vi.fn(), (view) => {
      must(view.players[2]).library = { count, cards: null }
    })
    expect(zones(2)[0]).toBe(first)
  })
})
