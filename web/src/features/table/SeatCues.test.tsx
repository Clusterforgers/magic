// Goal: in each form a seat takes (the 168 px pod of a duel, the one-line pod of three or four seats, the tile of the focus strip) the active seat has its name on a plate in the colour of its turn (gold for you, blue for an opponent; your pod keeps its glow, a tile its 3 px edge) and its board stands in a frame of that colour, a seat that holds priority without the turn has a dot named "Bo has priority", the active seat that holds priority too shows the plate alone, nothing shows before or after the turns, the room of the plate is there on every turn, the marks are the same under reduced motion and none of them moves, and they read the turn and priority alone, which every seat sees.
import { render, within } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { PlayState } from '@/play/store'
import { indexById } from '@/play/view'
import type { Stage, StateView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { buildFixture } from './dev/fixture'
import { PriorityDot, signRoom, TURN_FRAME, TURN_PLATE } from './PodParts'
import { SeatPanel } from './SeatPanel'
import { SeatArea } from './Seats'
import { SeatTile } from './SeatTile'

type Form = 'panel' | 'line' | 'tile'
const FORMS: Form[] = ['panel', 'line', 'tile']
/** The forms of a pod that can be the viewer's own; a tile stands for an opponent only. */
const PODS: Form[] = ['panel', 'line']

/** What a scene changes in the fixture: the fixture's own turn is Bo's (seat 1) and Alice (seat 0) holds priority. */
interface Scene {
  /** The seat whose turn it is. */
  active?: number
  /** The seat that holds priority; none for null. */
  holder?: number | null
  stage?: Stage
  /** Anything else to change in the view. */
  edit?: (view: StateView) => void
}

function show(form: Form, seat: number, scene: Scene = {}) {
  const fixture = buildFixture({
    seats: 5,
    permanents: 2,
    ...(scene.active === undefined ? {} : { active: scene.active }),
  })
  const state = (first: PlayState): PlayState => {
    const view = clone(must(first.view))
    if (scene.holder !== undefined)
      view.priority = scene.holder === null ? null : { holder: scene.holder, passed: [] }
    if (scene.stage !== undefined) view.stage = scene.stage
    scene.edit?.(view)
    return { ...first, view, objectsById: indexById(view.objects) }
  }
  const ui =
    form === 'tile' ? (
      <SeatTile seat={seat} focused={false} onFocusSeat={() => undefined} />
    ) : (
      <SeatPanel seat={seat} variant={form} />
    )
  return renderTable({ fixture, ui, state })
}

const root = (form: Form, seat: number): HTMLElement =>
  must(
    document.querySelector<HTMLElement>(
      form === 'tile' ? `[data-tile-seat="${seat}"]` : `section[data-seat="${seat}"]`,
    ),
  )
const dots = (form: Form, seat: number): HTMLElement[] => [
  ...root(form, seat).querySelectorAll<HTMLElement>('[data-slot="priority-dot"]'),
]
/** The box of a seat's dot and name. */
const plate = (element: HTMLElement): HTMLElement =>
  must(element.querySelector<HTMLElement>('[data-slot="name-plate"]'))
/** Whose turn the plate under a seat's name says it is, read from its fill. */
const turnOn = (element: HTMLElement): 'yours' | 'theirs' | null =>
  plate(element).classList.contains('bg-turn-you')
    ? 'yours'
    : plate(element).classList.contains('bg-turn-them')
      ? 'theirs'
      : null

function reduceMotion(): void {
  vi.stubGlobal('matchMedia', (query: string) => ({
    media: query,
    matches: query.includes('reduce'),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }))
}

afterEach(() => vi.unstubAllGlobals())

describe.each(FORMS)('the %s of the active opponent', (form) => {
  it('has its name on a plate in the blue of an opponent’s turn, and says so in its marks', () => {
    show(form, 1)
    const seat = root(form, 1)
    expect(turnOn(seat)).toBe('theirs')
    expect(plate(seat)).toHaveTextContent(/^Bo$/)
    if (form === 'tile') expect(seat).toHaveClass('inset-ring-3', 'inset-ring-turn-them')
    expect(seat).not.toHaveClass('your-turn-cue', 'inset-ring-turn-you-edge')
    expect(seat).toHaveAttribute('data-state', 'active')
  })

  it('draws no dot, since the edge already says whose turn it is', () => {
    show(form, 1)
    expect(dots(form, 1)).toHaveLength(0)
  })

  it('has neither the edge nor a dot on a seat that has no turn and no priority', () => {
    show(form, 2)
    expect(turnOn(root(form, 2))).toBeNull()
    expect(root(form, 2).className).not.toMatch(/inset-ring/)
    expect(dots(form, 2)).toHaveLength(0)
    expect(root(form, 2)).not.toHaveAttribute('data-state')
  })

  it('shows the edge alone on the active seat that also holds priority', () => {
    show(form, 1, { holder: 1 })
    expect(turnOn(root(form, 1))).toBe('theirs')
    expect(dots(form, 1)).toHaveLength(0)
    expect(root(form, 1)).toHaveAttribute('data-state', 'active priority')
    // The words of a seat in both states are still there for a screen reader.
    if (form === 'tile') expect(root(form, 1)).toHaveAccessibleName(expect.stringContaining('has priority'))
    else expect(root(form, 1)).toHaveTextContent('Active turn. Has priority.')
  })
})

describe.each(FORMS)('the %s of a seat that holds priority without the turn', (form) => {
  it('has a sign named after the seat and no edge', () => {
    show(form, 2, { holder: 2 })
    const [dot, ...more] = dots(form, 2)
    expect(more).toHaveLength(0)
    expect(within(root(form, 2)).getByRole('img', { name: 'Cy has priority' })).toBe(dot)
    expect(dot).toHaveAttribute('title', 'Cy has priority')
    expect(turnOn(root(form, 2))).toBeNull()
    expect(root(form, 2)).toHaveAttribute('data-state', 'priority')
  })

  it('says it in a word, so the cue is never colour alone and needs no pointer', () => {
    show(form, 2, { holder: 2 })
    const [dot] = dots(form, 2)
    expect(dot).toHaveTextContent('priority')
    expect(dot).toHaveClass('shrink-0')
    // A named image, not a coloured seat dot (which is decoration beside the name).
    expect(dot).toHaveAttribute('role', 'img')
    expect(dot).not.toHaveAttribute('aria-hidden')
    expect(root(form, 2).querySelectorAll('[data-slot="seat-dot"]')).toHaveLength(1)
  })

  it('takes the dot away with the priority, and moves it to the next holder', () => {
    const table = show(form, 2, { holder: 2 })
    expect(dots(form, 2)).toHaveLength(1)
    table.update((state) => {
      const view = clone(must(state.view))
      view.priority = { holder: 3, passed: [2] }
      return { view }
    })
    expect(dots(form, 2)).toHaveLength(0)
    expect(root(form, 2)).not.toHaveAttribute('data-state')
  })
})

describe.each(PODS)('the %s of the viewer', (form) => {
  it('has no sign of its own priority, which its buttons say', () => {
    show(form, 0)
    expect(turnOn(root(form, 0))).toBeNull()
    expect(dots(form, 0)).toHaveLength(0)
  })

  it('has the gold glow with a 3 px edge inside on its own turn, in place of any ring', () => {
    show(form, 0, { active: 0 })
    const seat = root(form, 0)
    expect(turnOn(seat)).toBe('yours')
    expect(seat).toHaveClass('your-turn-cue', '[--cue-edge:3px]')
    expect(seat.className).not.toMatch(/(^|\s)(inset-)?ring-/)
    expect(seat).toHaveAttribute('data-state', 'active priority')
    expect(dots(form, 0)).toHaveLength(0)
  })

  it('leaves an opponent who holds priority on the viewer’s turn with a dot and no edge', () => {
    show(form, 2, { active: 0, holder: 2 })
    expect(turnOn(root(form, 2))).toBeNull()
    expect(dots(form, 2)).toHaveLength(1)
  })
})

describe.each(FORMS)('the %s before and after the turns', (form) => {
  it.each<[string, Stage, number | undefined]>([
    ['the opening hands', 'Mulligan', undefined],
    ['a game that has not started', 'PreGame', undefined],
    ['a game that is over', 'Finished', 1],
  ])('shows no edge and no dot in %s', (_name, stage, winner) => {
    show(form, 1, {
      stage,
      holder: null,
      edit: (view) => {
        if (winner !== undefined) view.result = { Winner: winner }
      },
    })
    expect(turnOn(root(form, 1))).toBeNull()
    expect(root(form, 1).className).not.toMatch(/inset-ring|your-turn-cue/)
    expect(root(form, 1)).not.toHaveAttribute('data-state')
    expect(dots(form, 1)).toHaveLength(0)
  })
})

describe.each(PODS)('the %s of the viewer when the result is in', (form) => {
  it('shows no gold edge, whatever the view still says of the turn', () => {
    show(form, 0, {
      active: 0,
      edit: (view) => {
        view.result = 'Draw'
      },
    })
    expect(turnOn(root(form, 0))).toBeNull()
    expect(root(form, 0).className).not.toMatch(/your-turn-cue/)
  })
})

describe.each(FORMS)('the %s under reduced motion', (form) => {
  const marks = (seat: number, scene: Scene): string[] => {
    show(form, seat, scene)
    const element = root(form, seat)
    const names = [...element.querySelectorAll('[data-slot="priority-dot"]')].map((dot) => dot.className)
    const result = [element.className, ...names]
    document.body.innerHTML = ''
    return result
  }

  it.each<[string, number, Scene]>([
    ['the active opponent', 1, {}],
    ['the seat that holds priority', 2, { holder: 2 }],
    ['an idle seat', 3, {}],
  ])('draws the same marks on %s as with motion', (_name, seat, scene) => {
    const withMotion = marks(seat, scene)
    reduceMotion()
    expect(marks(seat, scene)).toEqual(withMotion)
  })

  it('has no class that moves: the edge and the dot are static, and the glow of the viewer’s pod is held to its stylesheet', () => {
    show(form, 1)
    show(form, 2, { holder: 2 })
    const moving = /animate-|transition|duration-|ease-|pulse/
    for (const seat of [root(form, 1), root(form, 2)]) expect(seat.className).not.toMatch(moving)
    expect(dots(form, 2)[0]?.className).not.toMatch(moving)
  })
})

describe.each(FORMS)('the %s and what the marks read', (form) => {
  it('is marked the same whatever else the seat’s figures say, since only the turn and priority count', () => {
    const plain = show(form, 2, { holder: 2 })
    const first = [root(form, 2).className, root(form, 2).getAttribute('data-state'), dots(form, 2).length]
    plain.unmount()
    show(form, 2, {
      holder: 2,
      edit: (view) => {
        const player = must(view.players[2])
        player.life = 3
        player.hand = { count: 0, cards: [] }
        player.mana = { counts: [4, 4, 4, 4, 4, 4] }
        must(view.players[1]).life = 99
      },
    })
    const second = [root(form, 2).className, root(form, 2).getAttribute('data-state'), dots(form, 2).length]
    expect(second).toEqual(first)
  })

  it('is told apart by the turn and priority of the view, the same for every seat that looks', () => {
    for (const viewer of [0, 3]) {
      const fixture = buildFixture({ seats: 5, permanents: 2, viewer, active: 2 })
      renderTable({
        fixture,
        ui:
          form === 'tile' ? (
            <SeatTile seat={2} focused={false} onFocusSeat={() => undefined} />
          ) : (
            <SeatPanel seat={2} variant={form} />
          ),
      })
      expect(root(form, 2).getAttribute('data-state')).toBe('active')
      expect(turnOn(root(form, 2))).toBe('theirs')
      document.body.innerHTML = ''
    }
  })
})

describe.each(FORMS)('the name plate of the %s', (form) => {
  it('changes its fill with the turn and nothing that takes room', () => {
    const boxOf = (seat: number, turn: string): string[] => {
      const fill = turn.split(' ')
      return [...plate(root(form, seat)).classList].filter((name) => !fill.includes(name))
    }
    show(form, 1)
    expect(plate(root(form, 1))).toHaveClass(...TURN_PLATE.them.split(' '))
    const active = boxOf(1, TURN_PLATE.them)
    document.body.innerHTML = ''
    show(form, 2)
    expect(boxOf(2, TURN_PLATE.them)).toEqual(active)
  })
})

describe('the frame of a board', () => {
  const areas = (): (string | null)[] =>
    [...document.querySelectorAll('[data-seat-area]')].map((area) => area.getAttribute('data-turn-of'))
  const area = (seat: number) => (
    <SeatArea seat={seat} size="medium" facing={seat === 0 ? 'near' : 'far'} pod="line" />
  )

  it.each([
    ['an opponent’s turn', 1, [null, 'them', null]],
    ['your turn', 0, ['you', null, null]],
  ] as const)('stands around the pod and the board of the active seat alone on %s', (_, active, expected) => {
    const fixture = buildFixture({ seats: 3, permanents: 2, active })
    renderTable({
      fixture,
      ui: (
        <>
          {[0, 1, 2].map((seat) => (
            <div key={seat}>{area(seat)}</div>
          ))}
        </>
      ),
    })
    expect(areas()).toEqual(expected)
    const framed = must(document.querySelector<HTMLElement>('[data-turn-of]'))
    expect(framed).toHaveClass(...TURN_FRAME[active === 0 ? 'you' : 'them'].split(' '))
    expect(framed.querySelector('[data-battlefield-seat]')).not.toBeNull()
    expect(framed.querySelector(`section[data-seat="${active}"]`)).not.toBeNull()
  })

  it.each(['Mulligan', 'Finished'] as const)('is not drawn in the stage %s', (stage) => {
    show('line', 1, { stage })
    expect(turnOn(root('line', 1))).toBeNull()
  })
})

describe('the room of a sign beside a name', () => {
  // A word where the name keeps its letters, the small sign where it would lose them.
  it.each([
    ['Bo', false, true, 'shared'],
    ['Bartholomew Longfellow', false, true, 'shared'],
    ['Bartholomew Longfellow', false, false, 'narrow'],
    ['Bo', true, true, 'small'],
  ] as const)(
    'beside %s on the row of the figures (away: %s, a chip: %s) is %s',
    (name, away, chip, room) => {
      expect(signRoom(name, away, chip, true)).toBe(room)
      const { container } = render(<PriorityDot label="has priority" room={room} />)
      for (const side of ['max', 'min'])
        expect(container.innerHTML.includes(`@${side}-[20rem]:hidden`)).toBe(room === 'shared')
    },
  )

  it.each([
    ['Bo', false, false, 'word'],
    ['Dee', false, false, 'word'],
    ['Bo', false, true, 'narrow'],
    ['Cora', false, false, 'narrow'],
    ['Bartholomew Longfellow', false, false, 'narrow'],
    ['Bartholomew Longfellow', false, true, 'narrow'],
    ['Bo', true, false, 'small'],
    ['Bo', true, true, 'small'],
    ['Bartholomew Longfellow', true, false, 'small'],
  ] as const)('beside %s (away: %s, a chip beside it: %s) is %s', (name, away, chip, room) => {
    expect(signRoom(name, away, chip)).toBe(room)
    const { container } = render(<PriorityDot label="has priority" room={room} />)
    const word = [...container.querySelectorAll('span')].find(
      (part) => part.textContent === 'priority' && part.childElementCount === 0,
    )
    expect(word === undefined).toBe(room === 'small')
    // In a tight row exactly one of the two shows: the same width hides the word and the small sign in turn.
    expect(word?.className.includes('@max-[13rem]:hidden') ?? false).toBe(room === 'narrow')
    expect(container.innerHTML.includes('@min-[13rem]:hidden')).toBe(room === 'narrow')
  })

  // A tile of a phone leaves 88 px beside the life total, where even "Ada" cuts "deciding" to "decid".
  it.each([
    ['word', '7.75rem'],
    ['narrow', '13rem'],
    ['shared', '20rem'],
  ] as const)('in the room "%s" the small sign stands for the word below %s', (room, width) => {
    const { container } = render(<PriorityDot label="has priority" room={room} />)
    const word = must(
      [...container.querySelectorAll('span')].find(
        (part) => part.textContent === 'priority' && part.childElementCount === 0,
      ),
    )
    expect(word).toHaveClass(`@max-[${width}]:hidden`)
    expect(word.nextElementSibling).toHaveClass(`@min-[${width}]:hidden`)
  })
})
