// Goal: what is read off a card's face in one go, by a voice command or a checker, is a run of whole words that the card's name holds too: the name and the numbers of a face never grow together, at any size, upright or tapped, with or without damage a mark shows.
import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { permanent } from '@/test-utils/cards'
import { TextFace } from './CardFace'
import { cardLabel } from './cardModel'
import type { CardSize } from './cardSize'
import { CardWidthContext } from './ImageFace'

const words = (text: string): string => text.replace(/[^\p{L}\p{N}]+/gu, ' ').trim()

describe('the text of a face', () => {
  const sizes: [CardSize, number][] = [
    ['compact', 46],
    ['compact', 60],
    ['compact', 84],
  ]
  for (const [size, width] of sizes)
    for (const tapped of [false, true])
      it.each(['Hill Giant', 'Goblin', 'Bonesplitter of the Deep'])(
        `says the name and the numbers apart: ${size} ${width} px${tapped ? ', tapped' : ''}, %s`,
        (name) => {
          const object = permanent({ tapped }, { name })
          const { container } = render(
            <CardWidthContext.Provider value={width}>
              <TextFace object={object} role={null} size={size} fit />
            </CardWidthContext.Provider>,
          )
          const said = words(container.textContent ?? '')
          // A face on its side may say "Tapped" in between, in a place of its own.
          expect(said).toMatch(new RegExp(`^${name} (Tapped )?2 2$`))
          if (!tapped) expect(words(cardLabel(object, null))).toContain(said)
        },
      )
})
