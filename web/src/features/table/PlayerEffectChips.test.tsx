// Goal: the effects on a player are chips at its seat in the panel and the one-line pod, each an icon and words with the sentence for a mouse, a press and a key, and one figure on a tile whose spoken name lists them; a press on a relic of a tile opens its card, the rest of the tile and a seat that can be picked keep the press; a seat without effects draws none.
import { useLayoutEffect } from 'react'
import { act, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { UserEvent } from '@testing-library/user-event'
import type { PlayState } from '@/play/store'
import type { PlayerEffect } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { CardPreview } from './CardPreview'
import { CombatProviders } from './combat/CombatProviders'
import { useDefenderStore } from './combat/defender'
import { withBoss } from './dev/devGame'
import { DEV_HERO_RELIC } from './dev/reworkedBoss'
import { buildFixture } from './dev/fixture'
import { SeatPanel } from './SeatPanel'
import { SeatTile } from './SeatTile'

const EFFECTS: PlayerEffect[] = ['CantLose', { Keyword: 'Hexproof' }, { ExtraLandPlays: 1 }]

function show(place: 'panel' | 'line' | 'tile', effects: PlayerEffect[]) {
  const ui =
    place === 'tile' ? (
      <SeatTile seat={1} focused={false} onFocusSeat={() => undefined} />
    ) : (
      <SeatPanel seat={1} variant={place} />
    )
  return renderTable({
    fixture: buildFixture({ seats: 3, permanents: 6 }),
    ui: <CombatProviders>{ui}</CombatProviders>,
    state: (state: PlayState) => {
      const view = clone(must(state.view))
      must(view.players[1]).effects = effects
      return { ...state, view }
    },
  })
}

const chips = () => [...document.querySelectorAll<HTMLElement>('[data-slot="player-effect"]')]

/** Presses the relic of an ally's tile; what opened and which boards were asked for. */
async function pressRelic(pickable: boolean) {
  const shown: number[] = []
  const Tile = () => {
    const store = useDefenderStore()
    useLayoutEffect(() => {
      if (pickable) store.publish({ seats: [1], chosen: null, onPick: () => undefined })
    }, [store])
    return <SeatTile seat={1} focused={false} onFocusSeat={(seat) => shown.push(seat)} />
  }
  const { user } = renderTable({
    fixture: withBoss(buildFixture({ seats: 3 }), 0, 2),
    ui: (
      <CombatProviders>
        <Tile />
        <CardPreview />
      </CombatProviders>
    ),
  })
  const relic = must(chips().find((chip) => chip.textContent.includes(DEV_HERO_RELIC)))
  await user.click(relic)
  const opened = screen.queryByTestId('card-preview') !== null
  // A card left open would take the first press of the next test.
  await user.keyboard('{Escape}')
  return { shown, opened }
}

describe('PlayerEffectChips', () => {
  it.each([
    [false, [], true],
    [true, [1], false],
  ])('a press on the relic of a tile that can be picked: %s', async (pickable, boards, opens) => {
    const { shown, opened } = await pressRelic(pickable)
    expect(shown).toEqual(boards)
    expect(opened).toBe(opens)
  })

  it.each(['panel', 'line'] as const)('draws a chip per effect in the %s pod, words and all', (place) => {
    show(place, EFFECTS)
    expect(chips().map((chip) => chip.textContent)).toEqual(["Can't lose", 'Hexproof', '+1 land'])
    expect(screen.getByRole('button', { name: /Bo can't lose the game\.$/ })).toBeInTheDocument()
    expect(chips().every((chip) => chip.dataset.tone !== undefined)).toBe(true)
  })

  it.each([
    ['a mouse', (user: UserEvent, chip: HTMLElement) => user.hover(chip)],
    ['a press', (user: UserEvent, chip: HTMLElement) => user.click(chip)],
    [
      'the keyboard',
      (user: UserEvent, chip: HTMLElement) => {
        act(() => chip.focus())
        return user.keyboard('{Enter}')
      },
    ],
  ])('says what an effect does to %s', async (_, reach) => {
    const { user } = show('panel', EFFECTS)
    await reach(user, must(chips()[0]))
    expect(await screen.findByText("Bo can't lose the game.")).toBeInTheDocument()
  })

  it('names every effect on a tile in its few words and all of them in the spoken name', () => {
    show('tile', EFFECTS)
    expect(chips().map((chip) => chip.textContent)).toEqual(["Can't lose", 'Hexproof', '+1 land'])
    expect(screen.getByRole('button', { name: /Show Bo's board/ })).toHaveAccessibleName(
      expect.stringContaining("Can't lose, Hexproof, +1 land"),
    )
  })

  it.each(['panel', 'line', 'tile'] as const)(
    "shows in the %s which colour each of the seat's costs stands for this round, as pips",
    (place) => {
      show(place, [
        {
          CostColorsDrawn: [
            ['Red', 'Green'],
            ['Green', 'Red'],
          ],
        },
        'CantLose',
      ])
      const drawn = must(document.querySelector('[data-slot="drawn-colors"]'))
      const pips = [...drawn.querySelectorAll('[data-pip]')].map((pip) => pip.getAttribute('data-pip'))
      expect(pips).toEqual(['R', 'G', 'G', 'R'])
      if (place === 'tile') {
        expect(chips().map((chip) => chip.textContent)).toEqual(["Can't lose"])
        expect(screen.getByRole('button', { name: /Show Bo's board/ })).toHaveAccessibleName(
          expect.stringContaining('Costs: red is green, green is red'),
        )
      } else {
        expect(
          screen.getByRole('button', { name: /Bo's costs change color: red is green, green is red/ }),
        ).toBeInTheDocument()
      }
    },
  )

  it.each(['panel', 'line', 'tile'] as const)(
    'draws nothing in the %s for a seat without effects',
    (place) => {
      show(place, [])
      expect(chips()).toEqual([])
    },
  )
})
