// Goal: a compact face narrower than NARROW_PX writes its name on two lines, so names that begin alike differ and a token of one word says that it is one, and on one line cut by an ellipsis where it lies on its side; its marks are glyphs (narrowMarks.test.tsx).
import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { permanent } from '@/test-utils/cards'
import { TextFace } from './CardFace'
import { NARROW_PX } from './cardSize'
import { CardWidthContext } from './ImageFace'

function draw(width: number, state = {}, name = 'Bonesplitter of the Deep', more = {}) {
  const object = permanent({ summoning_sick: true, ...state }, { name, ...more })
  return render(
    <CardWidthContext.Provider value={width}>
      <TextFace object={object} role={null} size="compact" fit />
    </CardWidthContext.Provider>,
  ).container
}

describe('narrow compact face', () => {
  it.each([
    [46, false],
    [60, true],
    [NARROW_PX - 1, true],
  ])('tells names that begin alike apart by a second line at %i px (a mark: %s)', (width, sick) => {
    const words = ['Goblin Chieftain', 'Goblin Warchief', 'Goblin Piker'].map((name) => {
      const line = draw(width, { summoning_sick: sick }, name).querySelector('[data-name]')
      expect(line?.className).toContain('line-clamp-2')
      return [...(line?.querySelectorAll('.truncate') ?? [])].map((word) => word.textContent)
    })
    expect(words).toEqual([
      ['Goblin', 'Chieftain'],
      ['Goblin', 'Warchief'],
      ['Goblin', 'Piker'],
    ])
  })

  it.each([60, NARROW_PX - 1])('draws a one-line name on its side at %i px', (width) => {
    const box = draw(width, { tapped: true })
    expect(box.querySelector('[data-name]')?.className).toContain('line-clamp-1')
    expect(box.querySelector('[data-name] .truncate')?.textContent).toBe('Bonesplitter of the Deep')
  })

  it.each<[string, number, object, string, 'Token' | 'Card', boolean]>([
    ['a token of one word', 60, {}, 'Goblin', 'Token', true],
    ['a token whose name takes both lines', 60, {}, 'Goblin Warrior', 'Token', false],
    ['a token on its side', 60, { tapped: true }, 'Goblin', 'Token', false],
    ['a card of one word', 60, {}, 'Goblin', 'Card', false],
    ['a token with room for its type line', NARROW_PX, {}, 'Goblin', 'Token', false],
  ])('says "Token" under the name: %s', (_what, width, state, name, kind, said) => {
    const line = draw(width, { summoning_sick: false, ...state }, name, { kind }).querySelector(
      '[data-slot="token-line"]',
    )
    expect(line?.textContent ?? null).toBe(said ? 'Token' : null)
  })

  it('keeps the word breaks at the narrow limit', () => {
    const box = draw(NARROW_PX)
    expect(box.querySelector('[data-name]')?.className).not.toContain('line-clamp-1')
  })
})
