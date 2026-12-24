// Goal: a table card draws its picture with the state over it — a stat badge only where power/toughness, loyalty or defense moved from the printed value, a battle's protector, chips in the art box, a support mark for manual clauses, the back for a card the viewer may not see — and Text only draws exactly the text face.
import { act, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { resetImageMemory } from '@/features/cards/CardImage'
import { IMAGE_CHOICE_KEY, resetImageChoice, setImageChoice } from '@/features/cards/imageSetting'
import type { CardDetail, ObjectView } from '@/protocol/generated'
import { card, permanent } from '@/test-utils/cards'
import { clone, must } from '@/test-utils/batches'
import { renderTable } from '@/test-utils/tableHarness'
import { indexById } from '@/play/view'
import { Card } from './Card'
import { statBadge } from './overlay'
import type { Printed, StatBadge } from './overlay'
import type { StatCounter } from './cardModel'
import { setDetailFetcher } from './printed'
import { TableMenu } from './TableMenu'

const ID = 900
const IDENTITY = { oracle_id: 'bears-oracle' }

afterEach(() => {
  resetImageMemory()
  resetImageChoice()
  window.localStorage.clear()
})

const stats = (power: string | null, toughness: string | null, loyalty: string | null = null): Printed => ({
  power,
  toughness,
  loyalty,
})

describe('statBadge', () => {
  const creature = (power: number, toughness: number): ObjectView => card({ power, toughness })
  const walker = card({ power: null, toughness: null, types: ['Planeswalker'] })
  const battle = card({ power: null, toughness: null, types: ['Battle'] })
  const fourDefense: Printed = { power: null, toughness: null, loyalty: null, defense: '4' }
  const loyal = (count: number): StatCounter => ({ kind: 'loyalty', count })
  const guard = (count: number): StatCounter => ({ kind: 'defense', count })
  const defenseBadge = (text: string, modified: StatBadge['modified']): StatBadge => ({
    kind: 'defense',
    text,
    modified,
  })
  it.each<[string, ObjectView, Printed, StatCounter | null, StatBadge | null]>([
    ['as printed', creature(2, 2), stats('2', '2'), null, null],
    ['pumped', creature(4, 4), stats('2', '2'), null, { kind: 'pt', text: '4/4', modified: 'up' }],
    ['shrunk', creature(1, 2), stats('2', '2'), null, { kind: 'pt', text: '1/2', modified: 'down' }],
    ['swapped', creature(3, 1), stats('1', '3'), null, { kind: 'pt', text: '3/1', modified: 'changed' }],
    ['star printed', creature(5, 5), stats('*', '*'), null, { kind: 'pt', text: '5/5', modified: null }],
    ['unknown printed', creature(2, 2), 'unavailable', null, { kind: 'pt', text: '2/2', modified: null }],
    ['still asking', creature(4, 4), 'loading', null, null],
    ['a card with no record', creature(4, 4), 'none', null, null],
    [
      'a token with no created numbers shows its real ones plainly',
      card({ kind: 'Token', power: 2, toughness: 2 }),
      'none',
      null,
      { kind: 'pt', text: '2/2', modified: null },
    ],
    [
      'a token as created',
      card({ kind: 'Token', power: 1, toughness: 1, printed_power: 1, printed_toughness: 1 }),
      'none',
      null,
      { kind: 'pt', text: '1/1', modified: null },
    ],
    [
      'a buffed token',
      card({ kind: 'Token', power: 3, toughness: 3, printed_power: 1, printed_toughness: 1 }),
      'none',
      null,
      { kind: 'pt', text: '3/3', modified: 'up' },
    ],
    [
      'a debuffed token',
      card({ kind: 'Token', power: 0, toughness: 1, printed_power: 1, printed_toughness: 1 }),
      'none',
      null,
      { kind: 'pt', text: '0/1', modified: 'down' },
    ],
    [
      'a face-down creature shows its 2/2 plainly, whatever the card behind it is',
      card({ face_down: true, power: 2, toughness: 2 }),
      stats('5', '5'),
      null,
      { kind: 'pt', text: '2/2', modified: null },
    ],
    [
      'a face-down card with no numbers',
      card({ face_down: true, power: null, toughness: null }),
      'none',
      null,
      null,
    ],
    [
      'loyalty as printed',
      walker,
      stats(null, null, '3'),
      loyal(3),
      { kind: 'loyalty', text: '3', modified: null },
    ],
    ['loyalty up', walker, stats(null, null, '3'), loyal(5), { kind: 'loyalty', text: '5', modified: 'up' }],
    [
      'loyalty down',
      walker,
      stats(null, null, '3'),
      loyal(1),
      { kind: 'loyalty', text: '1', modified: 'down' },
    ],
    [
      'the loyalty of a token planeswalker, which has no printed card to compare with',
      card({ kind: 'Token', power: null, toughness: null, types: ['Planeswalker'] }),
      'none',
      loyal(4),
      { kind: 'loyalty', text: '4', modified: null },
    ],
    [
      'the loyalty of a planeswalker with no record',
      walker,
      'none',
      loyal(2),
      { kind: 'loyalty', text: '2', modified: null },
    ],
    [
      'the defense of a token battle',
      card({ kind: 'Token', power: null, toughness: null, types: ['Battle'] }),
      'none',
      guard(5),
      defenseBadge('5', null),
    ],
    [
      'a token planeswalker that is also a creature shows its numbers',
      card({ kind: 'Token', power: 2, toughness: 2, types: ['Planeswalker', 'Creature'] }),
      'none',
      loyal(4),
      { kind: 'pt', text: '2/2', modified: null },
    ],
    [
      'a token planeswalker with no loyalty counters',
      card({ kind: 'Token', power: null, toughness: null, types: ['Planeswalker'] }),
      'none',
      null,
      null,
    ],
    ['defense as printed', battle, fourDefense, guard(4), defenseBadge('4', null)],
    ['defense down', battle, fourDefense, guard(2), defenseBadge('2', 'down')],
    ['defense up', battle, fourDefense, guard(6), defenseBadge('6', 'up')],
    ['defense with no printed record', battle, 'unavailable', guard(3), defenseBadge('3', null)],
    ['defense on a record without it', battle, stats(null, null), guard(3), defenseBadge('3', null)],
    ['no stats', card({ power: null, toughness: null }), stats(null, null), null, null],
  ])('%s', (_, object, printed, stat, badge) => {
    expect(statBadge(object, printed, stat)).toEqual(badge)
  })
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

const detail = (power: string, toughness: string): CardDetail =>
  ({
    faces: [{ power, toughness, loyalty: null }],
  }) as unknown as CardDetail

/** Draws the card and lets its picture load. */
async function loaded(object: ObjectView) {
  const view = renderCard(object)
  const img = must(view.container.querySelector('img'))
  act(() => fireEvent.load(img))
  await act(async () => {
    await Promise.resolve()
  })
  return view
}

describe('a card picture on the table', () => {
  it('asks for the picture the drawn width needs, by identity and face', () => {
    const { container } = renderCard(permanent({}, { identity: IDENTITY, face: 1 }))
    expect(must(container.querySelector('img')).getAttribute('src')).toBe(
      '/api/images/oracle/bears-oracle/1/small',
    )
  })

  it.each<[string, string, string, string | null]>([
    ['as printed', '2', '2', null],
    ['modified', '1', '1', 'up'],
  ])('a creature %s gets a badge only when it differs', async (_, power, toughness, modified) => {
    setDetailFetcher(() => Promise.resolve(detail(power, toughness)))
    const { container } = await loaded(permanent({}, { identity: IDENTITY, power: 2, toughness: 2 }))
    const badge = container.querySelector('[data-slot="card-pt"]')
    expect(badge?.getAttribute('data-modified') ?? null).toBe(modified)
    expect(badge === null).toBe(modified === null)
  })

  it.each<[string, number, string | null]>([
    ['at its printed defense', 4, null],
    ['after damage', 1, 'down'],
  ])('a battle %s shows its defense and its protector over the picture', async (_, count, modified) => {
    setDetailFetcher(() =>
      Promise.resolve({
        faces: [{ power: null, toughness: null, loyalty: null, defense: '4' }],
      } as unknown as CardDetail),
    )
    const { container } = await loaded(
      permanent(
        {},
        {
          identity: IDENTITY,
          types: ['Battle'],
          subtypes: ['Siege'],
          power: null,
          toughness: null,
          counters: [[{ Other: 'defense' }, count]],
          protector: 1,
        },
      ),
    )
    const badge = must(container.querySelector('[data-slot="card-defense"]'))
    expect(badge).toHaveTextContent(String(count))
    expect(badge.getAttribute('data-modified')).toBe(modified)
    expect(container.querySelector('[data-slot="card-counter"]')).toBeNull()
    expect(must(container.querySelector('[data-slot="card-protector"]')).getAttribute('title')).toMatch(
      /^Protected by \S/,
    )
  })

  it('draws the state over a loaded picture, and a tapped one says Tapped by its turn alone', async () => {
    setDetailFetcher(() => Promise.reject(new Error('offline')))
    const { container } = await loaded(
      permanent(
        { tapped: true, damage: 2 },
        {
          identity: IDENTITY,
          counters: [['+1/+1', 2]],
          manual: [{ text: 'Flip a coin.', reason: 'random' }],
        },
      ),
    )
    const overlay = must(container.querySelector('[data-slot="card-overlay"]'))
    expect(must(overlay.querySelector('[data-slot="card-status"]'))).toHaveAttribute('title', '2 damage')
    expect(must(overlay.querySelector('[data-slot="card-counter"]'))).toHaveAttribute(
      'title',
      '2 +1/+1 counters',
    )
    expect(overlay.textContent).not.toContain('Tapped')
    expect(container.querySelector('[data-slot="card-picture"]')).toHaveAttribute('data-turned', 'true')
    expect(must(container.querySelector('[data-slot="card-support"]')).getAttribute('title')).toContain(
      'Flip a coin.',
    )
    expect(container.querySelector('[data-slot="card-face"]')).toBeNull()
  })

  it('has no support mark for a card the engine runs whole', async () => {
    setDetailFetcher(() => Promise.reject(new Error('offline')))
    const { container } = await loaded(permanent({}, { identity: IDENTITY }))
    expect(container.querySelector('[data-slot="card-support"]')).toBeNull()
  })

  it('draws the back of a face-down card another seat holds', () => {
    renderCard(permanent({}, { face_down: true, name: '', types: [], subtypes: [], colors: [] }))
    expect(screen.getByRole('img', { name: 'Face-down card' })).toBeInTheDocument()
  })

  it('draws exactly the text face with Text only', () => {
    setImageChoice('text')
    const { container } = renderCard(permanent({}, { identity: IDENTITY }))
    expect(container.querySelector('img')).toBeNull()
    expect(container.querySelector('[data-slot="card-picture"]')).toBeNull()
    expect(container.querySelector('[data-slot="card-face"]')).not.toBeNull()
  })
})

describe('the Card images switch', () => {
  it('turns pictures off and on from the table menu and keeps the choice', () => {
    const noop = (): void => {}
    renderTable({
      ui: (
        <TableMenu
          mode="grid"
          onMode={noop}
          pinnedFocus={false}
          onFollow={noop}
          onConcede={noop}
          open
          onOpenChange={noop}
        />
      ),
    })
    const group = screen.getByRole('group', { name: 'Card images' })
    const text = within(group).getByRole('button', { name: 'Text only' })
    act(() => fireEvent.click(text))
    expect(text).toHaveAttribute('aria-pressed', 'true')
    expect(window.localStorage.getItem(IMAGE_CHOICE_KEY)).toBe('text')
    act(() => fireEvent.click(within(group).getByRole('button', { name: 'On' })))
    expect(window.localStorage.getItem(IMAGE_CHOICE_KEY)).toBe('on')
  })
})
