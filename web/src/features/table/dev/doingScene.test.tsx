// Goal: `?doing=1` shows what resolved abilities leave behind on real cards at every seat count and size of card, as pictures and as text faces: each state has its mark on the card and the same words in the card's spoken name and its preview, a player's marks stand at their name, the top bar lists what lasts or waits, equal-looking tokens that differ are apart, no mark hides behind a count, and a table without any of it draws none.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { resetImageChoice, setImageChoice } from '@/features/cards/imageSetting'
import { must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { CardFace } from '../CardFace'
import { doingOf } from '../doing'
import { buildFixture } from './fixture'
import { DOING_BASE_PERMANENTS, withDoing } from './doingScene'

afterEach(() => resetImageChoice())

const scene = (seats: number) => withDoing(buildFixture({ seats, permanents: DOING_BASE_PERMANENTS }))

const cardOf = (name: string): HTMLElement => {
  const labels = [...document.querySelectorAll<HTMLElement>('[data-object-id][aria-label]')]
  const found = labels.find((node) => node.getAttribute('aria-label')?.startsWith(name))
  if (found === undefined)
    throw new Error(`no ${name}: ${labels.map((node) => node.getAttribute('aria-label')).join(' | ')}`)
  return found
}
const marksOf = (card: HTMLElement): (string | null)[] =>
  [...card.querySelectorAll('[data-slot="card-doing"]')].map((mark) => mark.getAttribute('title'))

/** Card, the words of its mark. */
const STATES: readonly (readonly [string, string])[] = [
  ["Painter's Servant", 'Chosen color: Blue'],
  ['Cavern of Souls', 'Chosen creature type: Elf'],
  ['Pithing Needle', 'Chosen card name: Arcbound Ravager'],
  ['Stuffy Doll', 'Chosen player: Bo'],
  ['Outpost Siege', 'Chosen option: Khans'],
  ['Banisher Priest', 'Exiled with it: Serra Angel'],
  ['Isochron Scepter', 'Exiled with it: Counterspell'],
  ['Shivan Dragon', "Bo's card, controlled by you until end of turn (Act of Treason)"],
  ['Frost Titan', "Bo's card, controlled by you (Control Magic)"],
  ['Emrakul, the Aeons Torn', 'sacrifice Emrakul, the Aeons Torn (Sneak Attack)'],
  ['Kitchen Finks', 'Loses all abilities'],
  ['Goblin Guide', 'Goaded by you'],
]

describe('the table of what cards are doing', () => {
  it.each([2, 4])('marks every state on its card and in its name at %i seats', (seats) => {
    renderTable({ fixture: scene(seats) })
    for (const [name, words] of STATES) {
      const card = cardOf(name)
      expect(card.getAttribute('aria-label'), name).toContain(words)
      expect(marksOf(card).join('\n'), name).toContain(words)
    }
  })

  it('says the same words first in the preview', () => {
    renderTable({ fixture: scene(2) })
    for (const [name, words] of STATES) {
      act(() => cardOf(name).focus())
      const preview = screen.getByTestId('card-preview')
      const first = [...preview.querySelectorAll('[data-slot="preview-holds"], [data-slot="preview-doing"]')]
      // A tile writes what ties the card and its name on lines of their own.
      const text = first.map((part) => part.textContent).join('\n')
      expect(text, name).toContain(words.replace(/^Exiled with it: /, 'Exiled with it'))
    }
  })

  it('keeps the token that differs out of the pile of its likes', () => {
    renderTable({ fixture: scene(2) })
    const odd = [...document.querySelectorAll<HTMLElement>('[aria-label^="Soldier"]')].filter((node) =>
      node.getAttribute('aria-label')?.includes("Can't block"),
    )
    expect(odd).toHaveLength(1)
  })

  it('lists what lasts and waits in the top bar, with what it does and until when', () => {
    renderTable({ fixture: scene(2) })
    fireEvent.click(screen.getByRole('button', { name: 'On the table: Night, 3 in effect' }))
    const list = screen.getByRole('list', { name: 'In effect now' })
    const text = list.textContent
    expect(text).toContain('Night')
    expect(text).toContain('At the beginning of the next end step, sacrifice Emrakul, the Aeons Torn.')
    expect(text).toMatch(/SilenceyoursUntil end of turnBo can't cast spells\./)
    expect(text).toContain('Prevent all combat damage that would be dealt this turn.')
  })

  it.each([2, 4])('marks the monarch and the initiative at one seat each (%i seats)', (seats) => {
    renderTable({ fixture: scene(seats) })
    for (const crown of ['monarch', 'initiative'])
      expect(document.querySelectorAll(`[data-crown="${crown}"]`), crown).toHaveLength(1)
  })

  it.each([2, 4])('draws none of it on an ordinary table (%i seats)', (seats) => {
    renderTable({ fixture: buildFixture({ seats }) })
    for (const slot of ['card-doing', 'crown-mark', 'table-standing', 'card-counters-more'])
      expect(document.querySelectorAll(`[data-slot="${slot}"]`), slot).toHaveLength(0)
  })
})

describe('a face with many states', () => {
  const { view } = scene(2)
  const names = new Map(view.objects.map((object) => [object.id, object]))
  const at = {
    name: (seat: number) => must(view.players.find((player) => player.seat === seat)).seat.toString(),
    viewer: view.viewer,
    card: (id: number) => names.get(id),
    waits: [],
  }
  const kinds = ['images', 'text'] as const

  it.each(
    kinds.flatMap((kind) => (['compact', 'normal', 'medium'] as const).map((size) => [kind, size] as const)),
  )('wears at most two marks and counts the rest (%s, %s)', (kind, size) => {
    if (kind === 'text') setImageChoice('text')
    const base = must(view.objects.find((object) => object.name === 'Frost Titan'))
    const object = {
      ...base,
      chosen: { Color: 'Red' as const },
      modifiers: [...(base.modifiers ?? []), { effect: "Can't block", source: 'Falter', count: 1 }],
      exiled_with: [must(view.objects[0]).id],
    }
    const doing = doingOf(object, at)
    expect(doing).toHaveLength(4)
    const { container } = renderTable({
      ui: <CardFace object={object} role={null} size={size} links={{ doing }} />,
    })
    const marks = container.querySelectorAll('[data-slot="card-doing"]')
    expect(marks.length).toBeGreaterThanOrEqual(1)
    expect(marks.length).toBeLessThanOrEqual(2)
    expect(container.querySelector('[data-slot="card-doing-more"]')?.textContent).toBe(`+${4 - marks.length}`)
    expect(marks[0]?.getAttribute('data-kind')).toBe('restrict')
  })
})
