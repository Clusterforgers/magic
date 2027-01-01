// Goal: the clause the server marks for a spell's or trigger's question (the modes as it is cast, a number, how many cards to draw, a card choice) is marked in its own text under the asking card in the Stack panel, quoted under the question in the dock (the modes not quoted, being the choices), and in a phone's bar of fixed height under the question, a press opening the spell's words with the clause marked, in a duel and a grid of four. A delayed trigger that asks how many cards to draw shows its words on the stack and asks with the range.
import { fireEvent, render, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { must } from '@/test-utils/batches'
import { fixtureGame } from '../../dev/devGame'
import type { FixtureGameOptions } from '../../dev/devGame'
import { GameTable } from '../../GameTable'
import { TableOptionsContext } from '../../tableOptions'
import { saysAll, seenWords } from './asking'

type Viewport = { width: number; height: number }

const MODES: Array<[string, Partial<FixtureGameOptions>]> = [
  ['a duel', { seats: 2, board: 'duel' }],
  ['a grid of four', { seats: 4, permanents: 16 }],
]
const WINDOWS: Array<[string, Viewport, 'panel' | 'dock' | 'bar']> = [
  ['1400x900', { width: 1400, height: 900 }, 'panel'],
  ['a rail at 1100', { width: 1100, height: 800 }, 'dock'],
  ['a phone', { width: 390, height: 844 }, 'bar'],
]
const PROMPTS: Array<[string, string, boolean]> = [
  ['asked-modes', 'Choose one —', false],
  ['asked-number', 'Put up to two +1/+1 counters on target creature.', true],
  ['asked-draw', 'that player may draw up to two cards', true],
  ['asked-cards', 'Then put a card from your hand on top of your library.', true],
]

function table(prompt: string, options: Partial<FixtureGameOptions>, viewport: Viewport) {
  const game = fixtureGame({ seats: 2, board: 'duel', ...options, prompt })
  const view = render(
    <GameContext value={game}>
      <TableOptionsContext value={{ viewport }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  return {
    one: (selector: string): HTMLElement => must(view.container.querySelector<HTMLElement>(selector)),
    all: (selector: string): HTMLElement[] => [...view.container.querySelectorAll<HTMLElement>(selector)],
  }
}

describe.each(MODES)('the asked clause of a spell in %s', (_mode, options) => {
  describe.each(PROMPTS)('?prompt=%s', (prompt, clause, quoted) => {
    it.each(WINDOWS)('at %s', async (_window, viewport, home) => {
      const shown = table(prompt, options, viewport)
      expect(shown.one('[data-slot="decision-line"]')).toHaveAttribute('data-home', home)
      // A number on a phone stands in a window over the bar, which quotes the clause itself.
      const inBar = home === 'bar' && prompt === 'asked-cards'
      if (home === 'panel') {
        const marked = shown.one('[data-slot="decision-detail"] [data-slot="asked-clause"]')
        expect(marked.textContent).toContain(clause)
        expect(shown.all('[data-slot="asked-quote"]')).toHaveLength(0)
        return
      }
      const quotes = shown.all('[data-slot="asked-quote"]')
      if (quoted) {
        expect(quotes).toHaveLength(1)
        const quote = must(quotes[0])
        expect(quote).toHaveAttribute('data-where', inBar ? 'bar' : home === 'bar' ? 'window' : 'line')
        expect(quote.textContent).toContain(clause)
        expect(quote).toHaveAttribute('title', clause)
        if (inBar) {
          // On the question's own line; a press opens the spell's words with the clause marked.
          expect(quote.closest('[data-slot="prompt-sentence"]')).not.toBeNull()
          fireEvent.click(quote)
          const whole = await waitFor(() =>
            must(document.querySelector<HTMLElement>('[data-slot="asked-quote-whole"]')),
          )
          expect(must(whole.querySelector('[data-slot="asked-clause"]')).textContent).toContain(clause)
        }
      } else {
        expect(quotes).toHaveLength(0)
      }
    })
  })
})

describe.each(MODES)('a delayed trigger that asks how many cards to draw in %s', (_mode, options) => {
  const words = 'At the beginning of each upkeep, that player may draw up to two cards.'
  it.each(WINDOWS)('shows its words and asks with the range at %s', (_window, viewport, home) => {
    const shown = table('asked-draw', options, viewport)
    expect(shown.one('[data-slot="prompt-sentence"]').textContent).toContain(
      'Choose how many cards to draw, from 0 to 2.',
    )
    // The trigger's words: under the asking card in the Stack panel, else in its chip on the table.
    const chips = shown.all('[data-stack-chip]').map((chip) => chip.getAttribute('aria-label') ?? '')
    if (home === 'panel') {
      expect(shown.one('[data-slot="decision-detail"]').textContent).toContain(words)
    } else {
      // The name opens with what the chip shows: the effect before its event, on a phone's chip of the name alone neither.
      const [event, effect] = [words.slice(0, words.indexOf(',')), words.slice(words.indexOf(',') + 2, -1)]
      const said = home === 'bar' ? ` (${words})` : `: ${effect} (${event})`
      expect(chips.some((label) => label.includes(said))).toBe(true)
    }
  })
})

describe('a clause the question already says', () => {
  it.each([
    ['Counter target noncreature spell.', 'target noncreature spell', true],
    ['Draw a card?', 'You may draw a card.', true],
    ['Pay {1}, pay 3 life?', 'you may pay {1} and 3 life. If you do, put a card into your hand.', false],
    ['Sacrifice a creature.', 'You may sacrifice a creature. When you do, destroy target creature.', false],
    ['Destroy target creature.', 'target creature you control', false],
  ])('"%s" leaves nothing to quote of "%s": %s', (question, words, all) => {
    expect(saysAll(question, words)).toBe(all)
  })
  it('reads the words that are seen, without the keys only a screen reader is told', () => {
    const asked = (
      <>
        Draw {2} cards?<span className="sr-only"> Press Y for yes.</span>
      </>
    )
    expect(seenWords(asked)).toBe('Draw 2 cards?')
    expect(saysAll(seenWords(asked), 'you may draw 2 cards')).toBe(true)
  })
})

describe('the symbols of the asked clause', () => {
  it.each(WINDOWS.filter(([, , home]) => home !== 'panel'))('are drawn at %s', (_window, viewport) => {
    const quote = table('ask-may', { seats: 4 }, viewport).one('[data-slot="asked-quote"]')
    const seen = quote.cloneNode(true) as HTMLElement
    for (const told of seen.querySelectorAll('.sr-only')) told.remove()
    expect(seen.textContent).toContain('you may pay')
    expect(seen.textContent).not.toMatch(/[{}]/)
  })
})
