// Goal: a card draws every permanent state in words as well as shape (tapped, summoning sick, damage, power and toughness, attacking, blocked, blocking), keeps its seams for the decision layer, and shows a larger preview on hover and keyboard focus.
import { act, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { CombatView, ObjectView } from '@/protocol/generated'
import { card, forest, permanent } from '@/test-utils/cards'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { Card } from './Card'
import type { CardProps } from './Card'
import { indexById } from '@/play/view'

const ID = 900

interface Shown {
  object: ObjectView
  combat?: Partial<CombatView>
  props?: Partial<CardProps>
}

/** One card on its own, in the store as object 900, with an optional combat. */
function renderCard({ object, combat, props }: Shown) {
  return renderTable({
    ui: <Card id={ID} {...props} />,
    state: (state) => {
      const view = clone(must(state.view))
      view.objects = [...view.objects, { ...object, id: ID }]
      view.combat = { ...view.combat, attackers: [], ...combat }
      return { ...state, view, objectsById: indexById(view.objects) }
    },
  })
}

const face = (container: HTMLElement): HTMLElement =>
  must(container.querySelector<HTMLElement>('[data-slot="card-face"]'))
const button = (): HTMLElement => screen.getByRole('button')

describe('card face', () => {
  it('shows the name, mana cost, type line and power and toughness', () => {
    const { container } = renderCard({ object: card({ name: 'Hill Giant', colors: ['Red'] }) })
    const text = face(container)
    expect(text.querySelector('[data-name]')).toHaveTextContent('Hill Giant')
    expect(within(text).getByRole('img', { name: 'Mana cost: 1 generic, green' })).toBeInTheDocument()
    expect(within(text).getByText('Creature — Bear')).toBeInTheDocument()
    expect(within(text).getByText('2/2')).toBeInTheDocument()
    expect(text).toHaveAttribute('data-frame', 'red')
  })

  it('marks a cost a rule drew anew over the printed one, and only then', () => {
    const drawn = card({ name: 'Hill Giant', cost_now: [{ Generic: 1 }, { Colored: 'Red' }] })
    const { container, unmount } = renderCard({ object: drawn })
    const mark = must(container.querySelector<HTMLElement>('[data-slot="cost-now"]'))
    expect(
      within(mark).getByRole('img', { name: 'Costs now: 1 generic, red', hidden: true }),
    ).toBeInTheDocument()
    expect(
      within(face(container)).getByRole('img', { name: 'Mana cost now: 1 generic, red' }),
    ).toBeInTheDocument()
    expect(button()).toHaveAccessibleName(
      expect.stringContaining('cost 1 generic, red, printed cost 1 generic, green'),
    )
    unmount()
    const plain = renderCard({ object: card({ name: 'Hill Giant' }) })
    expect(plain.container.querySelector('[data-slot="cost-now"]')).toBeNull()
  })

  it('lists the keywords as plain text under the type line, and nothing for a card without any', () => {
    const { container } = renderCard({
      object: card({ name: 'Serra Angel', keywords: ['Flying', 'Vigilance'] }),
    })
    const keywords = must(container.querySelector('[data-slot="card-keywords"]'))
    expect(keywords).toHaveTextContent('Flying, Vigilance')
    expect(button()).toHaveAccessibleName(expect.stringContaining('flying, vigilance'))
  })

  it('has no keyword line for a card with no keywords', () => {
    const { container } = renderCard({ object: card() })
    expect(container.querySelector('[data-slot="card-keywords"]')).toBeNull()
  })

  it('has one obvious slot for card art', () => {
    const { container } = renderCard({ object: card() })
    expect(container.querySelectorAll('[data-slot="card-art"]')).toHaveLength(1)
  })

  it.each([
    [[], 'colorless'],
    [['White'], 'white'],
    [['Blue', 'Black'], 'gold'],
  ] as const)('draws colours %j in a %s frame', (colors, frame) => {
    const { container } = renderCard({ object: card({ colors: [...colors] }) })
    expect(face(container)).toHaveAttribute('data-frame', frame)
  })

  it('leaves out the cost and power of a land and names what it taps for', () => {
    const { container } = renderCard({ object: forest() })
    expect(within(face(container)).queryByRole('img')).toBeNull()
    expect(button()).toHaveAccessibleName('Forest, Basic Land — Forest, Tap: add green mana')
  })

  it('draws a card that is not a permanent too, without any state', () => {
    const { container } = renderCard({ object: card({ zone: { Hand: 0 }, permanent: null }) })
    expect(face(container)).not.toHaveClass('rotate-90')
    expect(within(face(container)).queryByText('Tapped')).toBeNull()
  })

  it('draws nothing for an object that is not in the view', () => {
    const { container } = renderTable({ ui: <Card id={31337} /> })
    expect(container.querySelector('[data-object-id]')).toBeNull()
  })
})

describe('permanent state is drawn as words, not colour alone', () => {
  it('lays a tapped card on its side inside the box of an upright one and says "Tapped"', () => {
    const { container } = renderCard({ object: permanent({ tapped: true }) })
    expect(face(container)).toHaveAttribute('data-turned', 'true')
    expect(face(container)).toHaveClass('h-[calc(var(--card-w)*5/7)]')
    expect(button()).toHaveClass('w-(--card-w)', 'h-(--card-h)')
    expect(button().className).not.toContain('w-(--card-h)')
    expect(within(face(container)).getByText('Tapped')).toBeInTheDocument()
    expect(button()).toHaveAttribute('data-tapped', 'true')
    expect(button()).toHaveAccessibleName(expect.stringContaining('tapped'))
  })

  it('shows the Tapped chip of a compact card as an icon whose word is for screen readers only', () => {
    const { container } = renderCard({ object: permanent({ tapped: true }), props: { size: 'compact' } })
    const chip = container.querySelector('[data-slot="card-status"]')
    expect(chip?.querySelector('svg')).not.toBeNull()
    expect(within(face(container)).getByText('Tapped')).toHaveClass('sr-only')
  })

  it('draws a phased-out card ghosted and says "Phased out"', () => {
    const { container } = renderCard({ object: permanent({ phased_out: true }) })
    expect(button()).toHaveAttribute('data-phased-out', 'true')
    expect(button()).toHaveClass('saturate-50')
    expect(within(face(container)).getByText('Phased out')).toBeInTheDocument()
    expect(button()).toHaveAccessibleName(expect.stringContaining('phased out'))
  })

  it('leaves an untapped card upright with no tapped label', () => {
    const { container } = renderCard({ object: permanent({}) })
    expect(face(container)).not.toHaveAttribute('data-turned')
    expect(face(container)).toHaveClass('h-(--card-h)')
    expect(within(face(container)).queryByText('Tapped')).toBeNull()
    expect(button()).not.toHaveAttribute('data-tapped')
  })

  it('says "Sick" for a summoning-sick creature', () => {
    const { container } = renderCard({ object: permanent({ summoning_sick: true }) })
    expect(within(face(container)).getByText('Sick')).toBeInTheDocument()
    expect(button()).toHaveAccessibleName(expect.stringMatching(/, sick, /))
  })

  it('counts the damage on a creature', () => {
    const { container } = renderCard({ object: permanent({ damage: 2 }) })
    expect(within(face(container)).getByText('2 dmg')).toBeInTheDocument()
    expect(button()).toHaveAccessibleName(expect.stringContaining('2 damage'))
  })

  it('shows the current power and toughness the layers give', () => {
    const { container } = renderCard({ object: card({ power: 5, toughness: 1 }) })
    expect(within(face(container)).getByText('5/1')).toBeInTheDocument()
  })

  it('says every state at once when there are several', () => {
    const { container } = renderCard({ object: permanent({ tapped: true, summoning_sick: true, damage: 1 }) })
    // Three words are wider than the one row of a card on its side, so each is its sign with the same words.
    const signs = [...face(container).querySelectorAll('[data-slot="card-status"][data-glyph]')]
    expect(signs.map((sign) => sign.getAttribute('title'))).toEqual(['Tapped', 'Summoning sick', '1 damage'])
  })

  it.each([
    [
      'attacking',
      { attackers: [{ object: ID, target: { Player: 1 }, blocked: false, blockers: [] }] },
      'Attacking',
    ],
    [
      'blocked',
      { attackers: [{ object: ID, target: { Player: 1 }, blocked: true, blockers: [5] }] },
      'Blocked',
    ],
    [
      'blocking',
      { attackers: [{ object: 5, target: { Player: 1 }, blocked: true, blockers: [ID] }] },
      'Blocking',
    ],
  ])('says "%s" for a card the combat names', (_role, combat, label) => {
    const { container } = renderCard({ object: permanent({}), combat })
    expect(within(face(container)).getByText(label)).toBeInTheDocument()
  })

  it('says nothing about combat for a card that takes no part', () => {
    const { container } = renderCard({ object: permanent({}) })
    for (const label of ['Attacking', 'Blocked', 'Blocking']) {
      expect(within(face(container)).queryByText(label)).toBeNull()
    }
  })

  it('updates when a batch changes the card, and only then', () => {
    const { container, update } = renderCard({ object: permanent({}) })
    update((state) => {
      const view = clone(must(state.view))
      const changed = must(view.objects.find((object) => object.id === ID))
      must(changed.permanent).tapped = true
      return { view, objectsById: indexById(view.objects) }
    })
    expect(within(face(container)).getByText('Tapped')).toBeInTheDocument()
  })
})

describe('compact cards', () => {
  it('keep the name, power and toughness and state but drop the cost and type line', () => {
    const { container } = renderCard({ object: permanent({ tapped: true }), props: { size: 'compact' } })
    const text = face(container)
    expect(text.querySelector('[data-name]')).toHaveTextContent('Grizzly Bears')
    expect(within(text).getByText('2/2')).toBeInTheDocument()
    expect(within(text).getByText('Tapped')).toBeInTheDocument()
    expect(within(text).queryByRole('img')).toBeNull()
    expect(within(text).queryByText('Creature — Bear')).toBeNull()
  })

  it('still say everything to a screen reader', () => {
    renderCard({ object: card(), props: { size: 'compact' } })
    expect(button()).toHaveAccessibleName('Grizzly Bears, 2/2, cost 1 generic, green, Creature — Bear')
  })
})

describe('the spoken name', () => {
  // Every word drawn on a face stands in the name, so a player who speaks to the page finds a card by what it shows.
  const words = (text: string) =>
    text
      .toLowerCase()
      .replace(/[^\p{L}\p{N}]+/gu, ' ')
      .trim()
  const drawn = (container: HTMLElement) =>
    [...face(container).querySelectorAll('*')]
      .filter((node) => node.closest('.sr-only, [role="img"], svg') === null)
      .flatMap((node) => [...node.childNodes])
      .filter((node) => node.nodeType === Node.TEXT_NODE)
      .map((node) => words(node.textContent ?? ''))
      .filter((text) => text !== '')
  const faces: [string, ObjectView][] = [
    ['an untapped creature', permanent({})],
    ['a creature that came this turn', permanent({ summoning_sick: true })],
    ['a tapped creature', permanent({ tapped: true })],
    ['a creature with keywords', permanent({}, { keywords: ['Flying', 'First strike'] })],
    ['a token', permanent({}, { kind: 'Token', name: 'Soldier', subtypes: ['Soldier'] })],
    [
      'a land',
      permanent({}, { name: 'Forest', types: ['Land'], subtypes: ['Forest'], power: null, toughness: null }),
    ],
  ]
  const sizes = ['full', 'compact'] as const

  it.each(faces.flatMap(([what, object]) => sizes.map((size) => [what, size, object] as const)))(
    'of %s at size %s holds every word on it',
    (_what, size, object) => {
      const { container } = renderCard({ object, props: size === 'compact' ? { size } : {} })
      const name = ` ${words(button().getAttribute('aria-label') ?? '')} `
      const seen = drawn(container)
      expect(seen.length).toBeGreaterThan(0)
      for (const text of seen) expect(name).toContain(` ${text} `)
    },
  )
})

describe('seams for the decision layer', () => {
  it('carries its object id', () => {
    renderCard({ object: card() })
    expect(button()).toHaveAttribute('data-object-id', String(ID))
  })

  it.each([
    ['legal', 'false', 'ring-primary', false],
    ['dimmed', 'false', null, false],
    ['selected', 'true', 'ring-selected', true],
  ] as const)('marks a %s card for the decision layer', (highlight, pressed, ring, checked) => {
    renderCard({ object: card(), props: { highlight } })
    expect(button()).toHaveAttribute('data-highlight', highlight)
    expect(button()).toHaveAttribute('aria-pressed', pressed)
    // A chosen card changes colour as well as width, and carries a check so colour is never the only sign.
    const rings = ['ring-primary', 'ring-selected'].filter((name) => button().classList.contains(name))
    expect(rings).toEqual(ring === null ? [] : [ring])
    expect(button().querySelector('[data-slot="chosen-mark"]') !== null).toBe(checked)
  })

  it('is not a toggle until something highlights it', () => {
    renderCard({ object: card() })
    expect(button()).not.toHaveAttribute('data-highlight')
    expect(button()).not.toHaveAttribute('aria-pressed')
  })

  it('calls onSelect with its id on a click, Enter and Space', async () => {
    const onSelect = vi.fn()
    const { user } = renderCard({ object: card(), props: { onSelect } })
    await user.click(button())
    await user.keyboard('{Enter}')
    await user.keyboard(' ')
    expect(onSelect).toHaveBeenCalledTimes(3)
    expect(onSelect).toHaveBeenCalledWith(ID, button())
  })

  it('does not need an onSelect', async () => {
    const { user } = renderCard({ object: card() })
    await user.click(button())
    expect(button()).toBeInTheDocument()
  })

  it('leaves the tab order when told it is not the tab stop', () => {
    renderCard({ object: card(), props: { tabbable: false } })
    expect(button()).toHaveAttribute('tabindex', '-1')
  })
})

describe('the preview', () => {
  const firstCard = (container: HTMLElement): HTMLElement =>
    must(container.querySelector<HTMLElement>('[data-battlefield-seat="1"] button[data-object-id]'))

  it('shows the large card with its abilities on hover and hides it when the pointer leaves', async () => {
    const { container, user } = renderTable({ seats: 2 })
    const land = firstCard(container)
    expect(screen.queryByTestId('card-preview')).toBeNull()
    await user.hover(land)
    const preview = screen.getByTestId('card-preview')
    expect(preview.querySelector('[data-slot="preview-mana"]')).toHaveTextContent('Taps for')
    expect(preview).toHaveTextContent('Basic Land')
    expect(preview).toHaveTextContent('On the battlefield. Controlled by Bo.')
    await user.unhover(land)
    expect(screen.queryByTestId('card-preview')).toBeNull()
  })

  it('shows the preview of a card that takes keyboard focus, and hides it on blur', async () => {
    const { container, user } = renderTable({ seats: 2 })
    const land = firstCard(container)
    act(() => land.focus())
    expect(await screen.findByTestId('card-preview')).toHaveTextContent('Basic Land')
    act(() => land.blur())
    expect(screen.queryByTestId('card-preview')).toBeNull()
    expect(user).toBeDefined()
  })

  it('says what a creature is doing in combat and what state it is in', async () => {
    const { container, user, fixture } = renderTable({ seats: 2 })
    const attacker = must(fixture.view.combat.attackers[0]).object
    await user.hover(must(container.querySelector<HTMLElement>(`button[data-object-id="${attacker}"]`)))
    const preview = screen.getByTestId('card-preview')
    expect(preview).toHaveTextContent('Attacking you, blocked')
    const state = within(preview).getByRole('list', { name: 'State' })
    expect([...state.querySelectorAll('li > [aria-hidden]')].map((chip) => chip.textContent)).toEqual([
      '4/4',
      'Tapped',
    ])
    // Its part in combat is said once, under "Combat".
    expect(preview.textContent?.split('blocked')).toHaveLength(2)
    // A card with nothing more to say has no such section.
    expect(preview).not.toHaveTextContent('No abilities.')
    expect(preview.querySelector('[data-slot="preview-rules"]')).toBeNull()
    expect(preview.querySelector('[data-slot="preview-keywords"]')).toBeNull()
  })

  it('lists the keywords of a creature in words', async () => {
    const { container, user, fixture } = renderTable({
      seats: 2,
      state: (state) => {
        const view = clone(must(state.view))
        const attacker = must(view.combat.attackers[0]).object
        view.objects = view.objects.map((object) =>
          object.id === attacker ? { ...object, keywords: ['Flying', 'First strike'] } : object,
        )
        return { ...state, view, objectsById: indexById(view.objects) }
      },
    })
    const attacker = must(fixture.view.combat.attackers[0]).object
    await user.hover(must(container.querySelector<HTMLElement>(`button[data-object-id="${attacker}"]`)))
    const preview = screen.getByTestId('card-preview')
    const keywords = must(preview.querySelector('[data-slot="preview-keywords"]'))
    expect([...keywords.querySelectorAll('li > span:first-child')].map((word) => word.textContent)).toEqual([
      'Flying',
      'First strike',
    ])
  })

  it('names the numbers lit up on an Attraction, and nothing for another card', async () => {
    const { container, user, fixture } = renderTable({
      seats: 2,
      state: (state) => {
        const view = clone(must(state.view))
        const attacker = must(view.combat.attackers[0]).object
        view.objects = view.objects.map((object) =>
          object.id === attacker ? { ...object, lights: [2, 6] } : object,
        )
        return { ...state, view, objectsById: indexById(view.objects) }
      },
    })
    const attacker = must(fixture.view.combat.attackers[0]).object
    await user.hover(must(container.querySelector<HTMLElement>(`button[data-object-id="${attacker}"]`)))
    expect(
      screen.getByTestId('card-preview').querySelector('[data-slot="preview-lights"]'),
    ).toHaveTextContent('2, 6')
    await user.unhover(must(container.querySelector<HTMLElement>(`button[data-object-id="${attacker}"]`)))
    await user.hover(firstCard(container))
    expect(screen.getByTestId('card-preview').querySelector('[data-slot="preview-lights"]')).toBeNull()
  })

  it('docks on the side away from the card', async () => {
    const { container, user } = renderTable({ seats: 2 })
    const land = firstCard(container)
    land.getBoundingClientRect = () => new DOMRect(10, 100, 60, 84)
    await user.hover(land)
    expect(screen.getByTestId('card-preview')).toHaveAttribute('data-dock', 'right')
    await user.unhover(land)
    land.getBoundingClientRect = () => new DOMRect(1300, 100, 60, 84)
    await user.hover(land)
    expect(screen.getByTestId('card-preview')).toHaveAttribute('data-dock', 'left')
  })

  it('pins on a click, stays when the pointer leaves, and closes with its button or Escape', async () => {
    const { container, user } = renderTable({ seats: 2 })
    const land = firstCard(container)
    await user.click(land)
    expect(screen.getByTestId('card-preview')).toHaveAttribute('data-pinned', 'true')
    await user.unhover(land)
    expect(screen.getByTestId('card-preview')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Close preview' }))
    expect(screen.queryByTestId('card-preview')).toBeNull()
    // The keyboard is free again: Space is the main button and not the card just read.
    expect(land).not.toHaveFocus()
    await user.click(land)
    expect(screen.getByTestId('card-preview')).toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByTestId('card-preview')).toBeNull()
  })

  it('pins on Enter of a card with no act, as it does on a click', async () => {
    const { container, user } = renderTable({ seats: 2 })
    act(() => firstCard(container).focus())
    await user.keyboard('{Enter}')
    expect(screen.getByTestId('card-preview')).toHaveAttribute('data-pinned', 'true')
    await user.keyboard('{Escape}')
    expect(screen.queryByTestId('card-preview')).toBeNull()
  })

  it('closes when the card it shows leaves the game', async () => {
    const { container, user, update } = renderTable({ seats: 2 })
    const land = firstCard(container)
    const id = Number(land.getAttribute('data-object-id'))
    await user.click(land)
    expect(screen.getByTestId('card-preview')).toBeInTheDocument()
    update((state) => {
      const view = clone(must(state.view))
      view.objects = view.objects.filter((object) => object.id !== id)
      view.battlefield = {
        count: view.battlefield.count - 1,
        cards: must(view.battlefield.cards).filter((other) => other !== id),
      }
      return { view, objectsById: indexById(view.objects) }
    })
    expect(screen.queryByTestId('card-preview')).toBeNull()
  })
})
