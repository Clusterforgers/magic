// Goal: the card preview says each thing once and only what there is to say: a land's tap is one line (its printed rule, or "Taps for" while no printed text is known), an activated ability and a clause played by hand are marks on their printed line, a lone keyword carries its reminder on its line, the state is chips, nothing stands under the picture, and a section with nothing to say is not drawn; pinned, Close gives the focus back to the card and Escape closes.
import { act, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { CardsApi } from '@/net/cards'
import { indexById } from '@/play/view'
import type { CardDetail, ObjectView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { GameTable } from './GameTable'
import { CardsApiContext } from './cardsContext'
import { buildFixture } from './dev/fixture'

const original = { width: window.innerWidth, height: window.innerHeight }

function resize(width: number, height: number): void {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height })
}

beforeEach(() => resize(1440, 900))
afterEach(() => resize(original.width, original.height))

const fixture = buildFixture({ seats: 2 })
const fighting = new Set(
  fixture.view.combat.attackers.flatMap((attacker) => [attacker.object, ...attacker.blockers]),
)
/** A permanent of the viewer of this type that is not in the fixture's combat. */
const on = (types: string): ObjectView =>
  must(
    fixture.view.objects.find(
      (object) =>
        object.zone === 'Battlefield' &&
        object.controller === 0 &&
        object.types.includes(types as never) &&
        !fighting.has(object.id),
    ),
  )
const LAND = on('Land')
const CREATURE = on('Creature')

/** The cards API that prints `text` on every card asked for, with the numbers given. */
const printing = (text: string, power: string | null = '2', toughness: string | null = '2'): CardsApi => ({
  search: () => Promise.reject(new Error('unused')),
  get: () =>
    Promise.resolve({
      faces: [
        {
          name: 'A card',
          mana_cost: '',
          type_line: 'Card',
          oracle_text: text,
          power,
          toughness,
          loyalty: null,
          defense: null,
          colors: [],
        },
      ],
    } as unknown as CardDetail),
})

/** Shows the preview of `card` changed by `change`, hovered or pinned, with `printed` as its printed text (none without). */
async function preview(
  card: ObjectView,
  change: (object: ObjectView) => void,
  printed: CardsApi | null,
  pin = false,
) {
  const table = renderTable({
    fixture,
    state: (state) => {
      const view = clone(must(state.view))
      const shown = must(view.objects.find((object) => object.id === card.id))
      if (printed === null) delete shown.identity
      else shown.identity = { oracle_id: `printed-${card.id}` }
      change(shown)
      return { ...state, view, objectsById: indexById(view.objects) }
    },
    ...(printed === null
      ? {}
      : {
          ui: (
            <CardsApiContext value={printed}>
              <GameTable />
            </CardsApiContext>
          ),
        }),
  })
  const button = must(table.container.querySelector<HTMLElement>(`button[data-object-id="${card.id}"]`))
  button.getBoundingClientRect = () => new DOMRect(100, 300, 60, 84)
  if (pin) await table.user.click(button)
  else await table.user.hover(button)
  await act(async () => {
    await Promise.resolve()
  })
  const panel = screen.getByTestId('card-preview')
  const slot = (name: string): HTMLElement | null => panel.querySelector(`[data-slot="${name}"]`)
  /** The card's words of every rules line, an ability's from `data-text`. */
  const lines = (): string[] =>
    [...panel.querySelectorAll('[data-slot="preview-rules"] > li')].map(
      (item) => item.querySelector<HTMLElement>('[data-text]')?.dataset.text ?? '',
    )
  return { ...table, panel, slot, lines, button }
}

/** How often the preview's details say `words`. */
const count = (panel: HTMLElement, words: string): number =>
  (must(panel.querySelector('[data-slot="preview-details"]')).textContent ?? '').split(words).length - 1

describe('a land in the preview', () => {
  it.each<[string, string | null, string[], boolean]>([
    [
      'with its printed reminder: the rule, once, and no "Taps for"',
      '({T}: Add {G}.)',
      ['{T}: Add {G}.'],
      false,
    ],
    ['with no printed text: "Taps for", once, and no ability in words', null, [], true],
    [
      'whose text names no symbol: the rule and what a tap gives now',
      '{T}: Add one mana of any color in your commander’s color identity.',
      ['{T}: Add one mana of any color in your commander’s color identity.'],
      true,
    ],
  ])('%s', async (_case, text, rules, taps) => {
    const { panel, slot, lines } = await preview(
      LAND,
      (object) => {
        object.abilities = [{ Mana: { produces: 'Green' } }]
        delete object.activated
      },
      text === null ? null : printing(text, null, null),
    )
    expect(lines()).toEqual(rules)
    expect(slot('preview-mana') !== null).toBe(taps)
    expect(count(panel, 'Taps for')).toBe(taps ? 1 : 0)
    expect(count(panel, 'Add')).toBe(rules.length)
    // The picture's column holds the picture alone.
    expect(must(slot('preview-picture')).children).toHaveLength(1)
    expect(slot('preview-oracle')).toBeNull()
    expect(panel).not.toHaveTextContent('No abilities.')
  })
})

describe('the rules text in the preview', () => {
  it('marks an activated ability on its printed line and lists it nowhere else', async () => {
    const { slot, lines, panel } = await preview(
      CREATURE,
      (object) => {
        object.activated = [{ cost: '{2}, {T}', effect: 'Draw a card.' }]
      },
      printing('Flying\n{2}, {T}: Draw a card.'),
    )
    expect(lines()).toEqual(['Flying', '{2}, {T}: Draw a card.'])
    expect(slot('preview-activated')).toBeNull()
    expect(count(panel, 'Draw a card.')).toBe(1)
    expect(within(panel).getByRole('list', { name: 'Rules text' })).toHaveClass('select-text')
  })

  it('lists an ability the card does not print under its own heading', async () => {
    const { slot, lines } = await preview(
      CREATURE,
      (object) => {
        object.activated = [{ cost: '{1}', effect: 'Scry 1.' }]
      },
      printing('Trample'),
    )
    expect(lines()).toEqual(['Trample'])
    expect(must(slot('preview-activated')).querySelectorAll('li')).toHaveLength(1)
  })

  it('marks a clause played by hand on its printed line, with the reason, and has no list of its own for it', async () => {
    const text = 'Whenever this creature attacks, flip a coin.'
    const { slot, panel } = await preview(
      CREATURE,
      (object) => {
        object.manual = [{ text, reason: 'The game flips no coins.' }]
        object.partial = true
      },
      printing(`Haste\n${text}`),
    )
    const marked = [...panel.querySelectorAll('[data-slot="preview-rules"] > li[data-hand]')]
    expect(marked).toHaveLength(1)
    expect(marked[0]).toHaveTextContent('You do this by hand. The game flips no coins.')
    expect(slot('preview-by-hand')).toBeNull()
    expect(count(panel, 'flip a coin.')).toBe(1)
  })

  it('gives a keyword alone on its line its reminder there, and explains it nowhere else', async () => {
    const { slot, panel } = await preview(
      CREATURE,
      (object) => {
        object.keywords = ['Flying']
      },
      printing('Flying'),
    )
    expect(must(slot('preview-reminder'))).toHaveTextContent(/blocked/)
    expect(slot('preview-keywords')).toBeNull()
    expect(count(panel, 'Flying')).toBe(1)
  })
})

describe('the state in the preview', () => {
  it('is chips: the size against the printed one, the counters and what the card is doing, each once', async () => {
    const { panel } = await preview(
      CREATURE,
      (object) => {
        object.power = 5
        object.toughness = 5
        object.counters = [['+1/+1', 3]]
        object.permanent = { tapped: true, damage: 1, summoning_sick: false }
      },
      printing('', '2', '2'),
    )
    const chips = [...within(panel).getByRole('list', { name: 'State' }).querySelectorAll('li')]
    expect(chips.map((chip) => chip.dataset.fact)).toEqual([
      'pt',
      'counter-+1/+1',
      'status-tapped',
      'status-1 damage',
    ])
    expect(chips[0]).toHaveTextContent('5/5printed 2/2')
    expect(chips[0]).toHaveAttribute('data-tone', 'up')
    expect(panel).not.toHaveTextContent('Status:')
  })

  it('draws no section that has nothing to say', async () => {
    const { panel, slot } = await preview(
      CREATURE,
      (object) => {
        object.keywords = []
        object.abilities = []
        delete object.activated
        delete object.manual
        delete object.counters
        delete object.modifiers
        delete object.attachments
        object.permanent = { tapped: false, damage: 0, summoning_sick: false }
      },
      printing('', String(CREATURE.power), String(CREATURE.toughness)),
    )
    expect(slot('preview-state')).toBeNull()
    expect(slot('preview-facts')).toBeNull()
    // The head, then where the card is: nothing between them.
    const details = must(slot('preview-details'))
    expect([...details.children].map((child) => child.getAttribute('data-slot'))).toEqual([
      'preview-head',
      'preview-where',
    ])
    expect(panel).toHaveTextContent('On the battlefield. Controlled by you.')
  })
})

describe('the pinned preview', () => {
  it.each<[string, number, number, string]>([
    ['a wide window', 1440, 900, 'wide'],
    ['a phone', 390, 844, 'sheet'],
  ])(
    'on %s closes with its button and with Escape, and gives the focus back only to a player on the keyboard',
    async (_w, w, h, layout) => {
      resize(w, h)
      const { panel, button, user } = await preview(CREATURE, () => undefined, printing('Flying'), true)
      expect(panel).toHaveAttribute('data-layout', layout)
      expect(panel).toHaveAttribute('data-pinned', 'true')
      await user.click(within(panel).getByRole('button', { name: 'Close preview' }))
      expect(screen.queryByTestId('card-preview')).toBeNull()
      // Space would play the card a mouse has just read.
      expect(button).not.toHaveFocus()
      await user.keyboard('{Tab}')
      act(() => button.focus())
      await user.keyboard('r')
      expect(screen.getByTestId('card-preview')).toHaveAttribute('data-pinned', 'true')
      await user.keyboard('{Escape}')
      expect(button).toHaveFocus()
    },
  )

  it('closes on a press outside the panel and its card', async () => {
    const { user, container } = await preview(CREATURE, () => undefined, null, true)
    await user.pointer({ keys: '[MouseLeft>]', target: must(container.firstElementChild) })
    expect(screen.queryByTestId('card-preview')).toBeNull()
  })
})
