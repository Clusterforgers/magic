// Goal: what is new about a permanent since the player's last turn is drawn on its text face, over its picture and on a pile, on the tile of an opponent whose board is not shown and on the count of what a full board hides, in the word itself wherever it has room and as a sign of its own where it would be cut, once and beside its other states; it is spoken in full, a pile says how many of its cards are new, and the mark is gone with the player's first play.
import { screen } from '@testing-library/react'
import type { ReactElement } from 'react'
import { describe, expect, it } from 'vitest'
import type { SinceTurn } from '@/play/sinceTurn'
import { indexById } from '@/play/view'
import type { ObjectView } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { card } from '@/test-utils/cards'
import { renderTable } from '@/test-utils/tableHarness'
import { Card } from './Card'
import { cardLabel, newsLabel, statusChips } from './cardModel'
import type { CardNews } from './cardModel'
import { SIGNS } from './cardSignList'
import { CardStack } from './CardStack'
import { SeatTile } from './SeatTile'
import { CAME, litBelow } from './useLitBelow'
import { signPx, statusGlyph } from './narrowMarks'

const bear = (over: Partial<ObjectView> = {}): ObjectView => card({ name: 'Grizzly Bears', ...over })
const sick = bear({ permanent: { tapped: false, damage: 0, summoning_sick: true } })

describe('the news on a card', () => {
  it.each<[CardNews, string, string]>([
    [{ what: 'New' }, 'New', 'new since your last turn'],
    [{ what: 'Grew' }, 'Grew', 'grew since your last turn'],
    [{ what: 'Taken' }, 'Taken', 'changed hands since your last turn'],
    [{ what: 'New', count: 3 }, '3 new', '3 of them new since your last turn'],
  ])('%o is drawn as "%s" and spoken in full', (news, label, words) => {
    expect(newsLabel(news)).toBe(label)
    const [chip] = statusChips(bear(), null, news)
    expect(chip).toEqual({ label, tone: 'quiet', kind: 'news' })
    // The sign of it is the word, so a narrow card has nothing to learn.
    const sign = statusGlyph(must(chip))
    expect(sign.text).toBe(label)
    expect(signPx(sign, 12)).toBeLessThan(48)
    expect(cardLabel(bear(), null, { news })).toContain(words)
  })

  it.each<CardNews>([{ what: 'New' }, { what: 'Grew' }, { what: 'Taken' }, { what: 'Taken', count: 12 }])(
    '%o is never wider than its room: the word, else a sign with the same words',
    (news) => {
      const chip = must(statusChips(bear(), null, news)[0])
      const wide = signPx(statusGlyph(chip), 12)
      for (const room of [18, 24, 32, 48, 80]) {
        const sign = statusGlyph(chip, room, 12)
        expect(signPx(sign, 12)).toBeLessThanOrEqual(room)
        expect(sign.text).toBe(wide <= room ? chip.label : '')
        expect(sign.words).toBe(statusGlyph(chip).words)
      }
    },
  )

  it('tells the three apart by their signs', () => {
    const icons = (['New', 'Grew', 'Taken'] as const).map(
      (what) => statusGlyph(must(statusChips(bear(), null, { what })[0]), 18, 12).icon,
    )
    expect(new Set(icons).size).toBe(3)
    for (const icon of icons) expect(SIGNS.some((sign) => sign.icon === icon)).toBe(true)
  })

  it.each<[string, CardNews | undefined, string[]]>([
    ['no news', undefined, ['Sick']],
    ['new, its controller having no turn', { what: 'New', idle: true }, ['New']],
    ['new under the player whose turn it is', { what: 'New', idle: false }, ['Sick', 'New']],
    ['grown', { what: 'Grew', idle: true }, ['Sick', 'Grew']],
  ])('of a summoning sick creature: %s', (_what, news, labels) => {
    expect(statusChips(sick, null, news).map((chip) => chip.label)).toEqual(labels)
  })
})

/** The bears `ids` on the table of a seat whose last turn left `then`. */
const show = (ui: ReactElement, ids: readonly number[], since: SinceTurn) =>
  renderTable({
    ui,
    state: (state) => {
      const view = clone(must(state.view))
      view.objects = [...view.objects, ...ids.map((id) => ({ ...bear(), id }))]
      return { ...state, view, objectsById: indexById(view.objects), since }
    },
  })
const known = (...ids: number[]): SinceTurn['then'] =>
  new Map(ids.map((id) => [id, { controller: bear().controller, size: 99 }]))
const news = (container: HTMLElement) => container.querySelector('[data-tone="quiet"]')?.textContent

describe('the news on the table', () => {
  it.each<[string, boolean, string | undefined]>([
    ['until the first play', true, 'New'],
    ['and no longer', false, undefined],
  ])('stands on a card %s', (_what, open, mark) => {
    const { container } = show(<Card id={900} />, [900], { open, then: known() })
    expect(news(container)).toBe(mark)
    expect(screen.getByRole('button').getAttribute('aria-label')?.includes('new since')).toBe(open)
  })

  it.each<[string, number[], string | undefined, string]>([
    ['all of them', [], 'New', 'new since your last turn'],
    ['some of them', [900, 902], '1 new', '1 of them new since your last turn'],
    ['none of them', [900, 901, 902], undefined, 'Grizzly Bears'],
  ])('says of a pile that %s are new', (_what, old, mark, words) => {
    const pile = [900, 901, 902]
    const { container } = show(
      <CardStack id={900} count={3} members={pile} onOpen={() => undefined} />,
      pile,
      { open: true, then: known(...old) },
    )
    expect(news(container)).toBe(mark)
    expect(screen.getByRole('button')).toHaveAccessibleName(expect.stringContaining(words))
  })
})

describe('the news of a board that is not in sight', () => {
  const owner = bear().controller
  it.each<[string, number[], boolean, boolean, string | undefined]>([
    ['how many came', [901], false, true, '2 new'],
    ['nothing when none came', [900, 901, 902], false, true, undefined],
    ['nothing when its board is the one shown', [], true, true, undefined],
    ['nothing after the first play', [], false, false, undefined],
  ])('the tile says %s', (_what, old, focused, open, words) => {
    const ids = [900, 901, 902]
    const { container } = renderTable({
      ui: <SeatTile seat={owner} focused={focused} onFocusSeat={() => undefined} />,
      state: (state) => {
        const view = clone(must(state.view))
        view.objects = ids.map((id) => ({ ...bear(), id }))
        return { ...state, view, objectsById: indexById(view.objects), since: { open, then: known(...old) } }
      },
    })
    expect(container.querySelector('[data-slot="tile-news"]')?.textContent).toBe(words)
    const spoken = words === undefined ? 'board' : `${words} since your last turn`
    expect(screen.getByRole('button')).toHaveAccessibleName(expect.stringContaining(spoken))
  })

  it('counts below the edge of a board only what came', () => {
    const zone = document.createElement('div')
    Object.defineProperty(zone, 'clientHeight', { value: 100 })
    const rows: [string, number][] = [
      ['New', 20],
      ['New', 140],
      ['Grew', 140],
      ['', 140],
    ]
    for (const [what, top] of rows) {
      const button = document.createElement('button')
      button.dataset.objectId = String(top)
      if (what !== '') button.dataset.news = what
      Object.defineProperty(button, 'offsetTop', { value: top })
      zone.append(button)
    }
    expect(litBelow(zone, CAME)).toHaveLength(1)
    expect(litBelow(zone)).toHaveLength(0)
  })
})
