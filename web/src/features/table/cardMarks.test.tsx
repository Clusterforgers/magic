// Goal: the marks over a card picture are small and sit at its corners — damage, counters and attachments at the foot, identity and combat marks at the head, summoning sickness as an icon and a slight dim — move with a card that lies on its side, show the real power and toughness of a token or a face-down creature, and a token without a picture still looks like a card.
import { act, fireEvent, screen } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { resetImageMemory } from '@/features/cards/CardImage'
import { resetImageChoice } from '@/features/cards/imageSetting'
import { indexById } from '@/play/view'
import type { CardDetail, ObjectView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { permanent } from '@/test-utils/cards'
import { renderTable } from '@/test-utils/tableHarness'
import { Card } from './Card'
import { setDetailFetcher } from './printed'

const ID = 900
const IDENTITY = { oracle_id: 'giant-oracle' }

afterEach(() => {
  resetImageMemory()
  resetImageChoice()
  window.localStorage.clear()
})

function renderCard(object: ObjectView) {
  return renderTable({
    ui: <Card id={ID} />,
    state: (state) => {
      const view = clone(must(state.view))
      view.objects = [...view.objects, { ...object, id: ID }]
      return { ...state, view, objectsById: indexById(view.objects) }
    },
  })
}

/** Draws the card and lets its picture load, so the marks sit over the picture. */
async function loaded(object: ObjectView) {
  const view = renderCard(object)
  act(() => fireEvent.load(must(view.container.querySelector('img'))))
  await act(async () => {
    await Promise.resolve()
  })
  return view
}

const footOf = (container: HTMLElement) => container.querySelector('[data-slot="card-marks-foot"]')
const headOf = (container: HTMLElement) => container.querySelector('[data-slot="card-marks-head"]')
const statusTexts = (container: HTMLElement): string[] =>
  [...container.querySelectorAll('[data-slot="card-status"]')].map((chip) => chip.textContent ?? '')

const printedFaces = (power: string, toughness: string): CardDetail =>
  ({ faces: [{ name: 'Hill Giant', power, toughness, loyalty: null }] }) as unknown as CardDetail

const offline = (): void => setDetailFetcher(() => Promise.reject(new Error('offline')))

/** What an eye reads of a chip: its text without the words for a screen reader. */
const drawn = (chip: Element): string => {
  const copy = chip.cloneNode(true) as Element
  for (const hidden of copy.querySelectorAll('.sr-only')) hidden.remove()
  return copy.textContent
}

describe('the marks over a picture are small and sit at its corners', () => {
  it('draws summoning sickness as a small icon and a slight dim, never as a label', async () => {
    offline()
    const { container } = await loaded(permanent({ summoning_sick: true }, { identity: IDENTITY }))
    expect(must(headOf(container)).querySelector('[data-slot="card-sick"]')).not.toBeNull()
    expect(container.querySelector('[data-slot="card-dim"]')).not.toBeNull()
    expect(statusTexts(container)).toEqual([])
  })

  it('draws no dim for a permanent that can act', async () => {
    offline()
    const { container } = await loaded(permanent({}, { identity: IDENTITY }))
    expect(container.querySelector('[data-slot="card-dim"]')).toBeNull()
  })

  it.each<[NonNullable<ObjectView['counters']>[number], string, string]>([
    [['+1/+1', 2], '+1/+1 ×2', 'up'],
    [['-1/-1', 1], '−1/−1', 'down'],
    [['poison', 1], 'poison', 'plain'],
    [['charge', 3], 'charge ×3', 'plain'],
    [[{ Other: 'oil' }, 1], 'oil', 'plain'],
  ])('puts damage and the counters %j at the foot, each as one small chip', async (counter, text, tone) => {
    offline()
    const { container } = await loaded(permanent({ damage: 1 }, { identity: IDENTITY, counters: [counter] }))
    const foot = must(footOf(container))
    expect([...foot.children].map(drawn)).toEqual(['1 dmg', text])
    expect(foot.querySelector('[data-slot="card-counter"]')?.getAttribute('data-tone')).toBe(tone)
  })

  it('shows the kind that matters most and how many others there are, their names in the words of that mark', async () => {
    offline()
    const counters: ObjectView['counters'] = [
      ['+1/+1', 2],
      ['-1/-1', 1],
      ['poison', 1],
      ['charge', 3],
      [{ Other: 'oil' }, 1],
    ]
    const { container } = await loaded(permanent({ damage: 1 }, { identity: IDENTITY, counters }))
    expect([...must(footOf(container)).children].map(drawn)).toEqual(['1 dmg', '+1/+1 ×2', '4 more'])
    const mark = must(footOf(container)).querySelector('[data-slot="card-counters-more"]')
    expect(mark?.getAttribute('title')).toBe(
      '1 -1/-1 counter, 1 poison counter, 3 charge counters, 1 oil counter',
    )
  })

  it('puts the identity marks at the head and keeps them out of the foot', async () => {
    offline()
    const { container } = await loaded(
      permanent({ prepared: true }, { identity: IDENTITY, copy: {}, face: 1 }),
    )
    expect(must(headOf(container)).textContent).toBe('Back faceCopyPrepared')
    expect(footOf(container)).toBeNull()
  })

  it('draws nothing at the corners of a plain permanent', async () => {
    offline()
    const { container } = await loaded(permanent({}, { identity: IDENTITY }))
    expect(footOf(container)).toBeNull()
    expect(headOf(container)).toBeNull()
  })

  it('moves the corners with a card that lies on its side', async () => {
    offline()
    const { container } = await loaded(
      permanent({ tapped: true, damage: 1 }, { identity: IDENTITY, copy: {} }),
    )
    expect(must(must(footOf(container)).closest('[data-slot="card-foot-stack"]')).className).toContain(
      'top-[3%]',
    )
    expect(must(headOf(container)).className).toContain('bottom-[3%]')
  })
})

describe('real power and toughness', () => {
  const token = (over: Partial<ObjectView> = {}): ObjectView =>
    permanent(
      {},
      {
        kind: 'Token',
        name: 'Thopter',
        types: ['Creature'],
        subtypes: ['Thopter'],
        power: 2,
        toughness: 2,
        ...over,
      },
    )

  it('shows the numbers of a token plainly, since its picture has nothing to compare with', async () => {
    const { container } = await loaded(token())
    const badge = must(container.querySelector('[data-slot="card-pt"]'))
    expect(badge).toHaveTextContent('2/2')
    expect(badge).not.toHaveAttribute('data-modified')
  })

  it.each([
    ['with no card behind it', {}],
    ['with a card behind it that has no loyalty on record', { identity: IDENTITY }],
  ])('shows the loyalty of a token planeswalker %s', async (_name, over) => {
    offline()
    const { container } = await loaded(
      permanent(
        {},
        {
          kind: 'Token',
          name: 'Jace',
          types: ['Planeswalker'],
          power: null,
          toughness: null,
          counters: [['loyalty', 4]],
          ...over,
        },
      ),
    )
    const badge = must(container.querySelector('[data-slot="card-loyalty"]'))
    expect(badge).toHaveTextContent('4')
    expect(badge).not.toHaveAttribute('data-modified')
  })

  it('shows the 2/2 of a face-down creature plainly, even where the card behind it is a 5/5', async () => {
    setDetailFetcher(() => Promise.resolve(printedFaces('5', '5')))
    const { container } = await loaded(
      permanent({}, { identity: IDENTITY, face_down: true, power: 2, toughness: 2 }),
    )
    const badge = must(container.querySelector('[data-slot="card-pt"]'))
    expect(badge).toHaveTextContent('2/2')
    expect(badge).not.toHaveAttribute('data-modified')
  })

  it('shows what a face-down creature of another seat carries on its back', () => {
    const { container } = renderCard(
      permanent(
        { damage: 1 },
        {
          face_down: true,
          name: '',
          types: ['Creature'],
          subtypes: [],
          colors: [],
          power: 2,
          toughness: 2,
          counters: [['+1/+1', 1]],
        },
      ),
    )
    expect(screen.getByRole('img', { name: 'Face-down card' })).toBeInTheDocument()
    expect(must(container.querySelector('[data-slot="card-pt"]'))).toHaveTextContent('2/2')
    expect(must(footOf(container)).textContent).toBe('1 dmg+1/+1')
    expect(statusTexts(container)).toEqual(['1 dmg', 'Face down'])
  })

  it('draws a token whose picture is missing as a card: the back’s colours, its name, type and numbers', () => {
    const { container } = renderCard(token())
    const face = must(container.querySelector('[data-slot="card-face"]'))
    expect(face.className).toContain('bg-card-back')
    expect(face).toHaveTextContent('Thopter')
    expect(must(container.querySelector('[data-slot="card-type-line"]'))).toHaveTextContent(
      'Token Creature — Thopter',
    )
    expect(face).toHaveTextContent('2/2')
  })

  it('draws the loyalty of a token planeswalker whose picture is missing in the stat box', () => {
    const { container } = renderCard(
      permanent(
        {},
        {
          kind: 'Token',
          name: 'Jace',
          types: ['Planeswalker'],
          power: null,
          toughness: null,
          counters: [['loyalty', 4]],
        },
      ),
    )
    expect(must(container.querySelector('[data-slot="card-face"]'))).toHaveTextContent('4')
  })

  it('draws a card whose picture is missing in its own colour, not the back’s', () => {
    const { container } = renderCard(permanent({}, { identity: IDENTITY }))
    expect(must(container.querySelector('[data-slot="card-face"]')).className).not.toContain('bg-card-back')
  })

  it('marks what a seat gave the card by hand at the head, one mark each', async () => {
    const { container } = await loaded(
      permanent({}, { identity: IDENTITY, granted: ['Deathtouch', 'has haste'] }),
    )
    const marks = [...container.querySelectorAll('[data-slot="card-granted"]')].map(
      (mark) => mark.textContent,
    )
    expect(marks).toEqual(['+ Deathtouch', '+ has haste'])
  })
})
