// Goal: a sentence of the table draws every symbol in braces as the disc of a card's cost at the height of its words (mana of each kind, X, tap and untap), keeps the printed symbols for a screen reader and for copying, leaves a line without symbols and an unknown brace as plain words, and the lines that reach the screen with a cost in them (the reason in a card's preview, the log, a commander's tax chip, a refusal) draw it so.
import { act, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { PriorityOptions } from '@/protocol/generated'
import { GameContext } from '@/features/game/gameContext'
import { ServerNotice } from '@/features/game/ServerNotice'
import { must } from '@/test-utils/batches'
import { renderTable, TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { TaxChips } from './CommanderChips'
import { fixtureGame } from './dev/devGame'
import { buildFixture } from './dev/fixture'
import { GameTable } from './GameTable'
import { symbolPieces } from './rulesText'
import { SYMBOL_INLINE, SymbolText } from './SymbolText'
import { TableOptionsContext } from './tableOptions'
import { whyLine } from './whyWords'

const symbolsOf = (root: Element): string[] =>
  [...root.querySelectorAll('[data-symbol]')].map((mark) => mark.getAttribute('data-symbol') ?? '')

describe('symbolPieces', () => {
  it.each([
    ['Needs {5}{U}: you have 0 mana available.', ['5', 'U']],
    ['Nothing you have makes {U}.', ['U']],
    ['Pay {W/U}{2/R}{G/P} or {C}', ['W/U', '2/R', 'G/P', 'C']],
    ['{X}{X}{G}: put X counters on it', ['X', 'X', 'G']],
    ['No legal target.', []],
  ])('%s', (text, symbols) => {
    const pieces = symbolPieces(text)
    expect(pieces.map((piece) => piece.text).join('')).toBe(text)
    expect(pieces.flatMap((piece) => (piece.kind === 'mana' ? [piece.pip.symbol] : []))).toEqual(symbols)
    // A sentence is not rules text: "target" is a word like any other.
    expect(pieces.some((piece) => piece.kind === 'target')).toBe(false)
  })

  it('reads the tap and untap marks, and leaves a brace it cannot draw as text', () => {
    expect(symbolPieces('{T}, {Q}: {E}').map((piece) => piece.kind)).toEqual([
      'tap',
      'text',
      'untap',
      'text',
      'text',
    ])
  })
})

describe('SymbolText', () => {
  it.each([
    ['Needs {5}{U}: you have 0 mana available. Nothing you have makes {U}.', ['5', 'U', 'U']],
    ['Cast 2× · tax {4}', ['4']],
    ['You spend {G}{G}{G}', ['G', 'G', 'G']],
    ['{T}: Add {C}', ['tap', 'C']],
    ['X must be at least 1: that costs {X}{G}', ['X', 'G']],
  ])('draws the symbols of "%s" and keeps its words', (text, symbols) => {
    const { container } = render(
      <p>
        <SymbolText text={text} />
      </p>,
    )
    expect(symbolsOf(container)).toEqual(symbols)
    // The printed line is what a screen reader hears and a copy takes.
    expect(container.textContent).toBe(text)
    for (const mark of container.querySelectorAll('[data-symbol]')) {
      const [spoken, drawn] = [...mark.children]
      expect(spoken).toHaveClass('sr-only')
      expect(drawn).toHaveAttribute('aria-hidden', 'true')
      // As high as the words around it: sized in em, inline.
      for (const name of SYMBOL_INLINE.split(' ')) expect(drawn).toHaveClass(name)
    }
  })

  it('draws a line without symbols as it is, and the words between symbols through `words`', () => {
    const plain = render(
      <p>
        <SymbolText text="No legal target." />
      </p>,
    )
    expect(plain.container.querySelector('p')?.innerHTML).toBe('No legal target.')
    const marked = render(
      <p>
        <SymbolText text="Pay {2} for flying" words={(part) => <b>{part}</b>} />
      </p>,
    )
    expect([...marked.container.querySelectorAll('b')].map((word) => word.textContent)).toEqual([
      'Pay ',
      ' for flying',
    ])
  })
})

describe('the lines of the table that hold a cost', () => {
  const fixture = buildFixture({ seats: 2 })
  const hand = must(fixture.view.players[0]?.hand.cards)
  const spell = must(
    hand.find((id) => !fixture.view.objects.find((object) => object.id === id)?.types.includes('Land')),
  )

  it('draws the cost in the reason of a card that cannot be paid for', async () => {
    const why = { Mana: { cost: [{ Generic: 5 }, { Colored: 'Blue' }], available: 0, missing: ['Blue'] } }
    const line = whyLine({ name: 'Air Elemental', doing: 'cast' }, 'Mana', why as never)
    expect(line).toContain('{5}{U}')
    const options: PriorityOptions = {
      playable_lands: [],
      castable: [],
      mana_abilities: [],
      can_act: false,
      can_pass: true,
      unplayable: [{ card: spell, reason: 'Mana', why: why as never }],
    }
    const { container, user } = renderTable({
      state: (state) => ({
        ...state,
        pending: { id: 4, decision: { player: 0, kind: { Priority: options } } },
      }),
    })
    await user.hover(must(container.querySelector<HTMLElement>(`button[data-object-id="${spell}"]`)))
    await act(async () => {})
    const reason = must(screen.getByTestId('card-preview').querySelector('[data-slot="preview-reason"]'))
    expect(symbolsOf(reason).slice(0, 2)).toEqual(['5', 'U'])
    expect(reason.textContent).toContain('{5}{U}')
  })

  it('draws the cost a question asks for, beside the chip of the card that asks', async () => {
    render(
      <GameContext value={fixtureGame({ seats: 2, prompt: 'ask-may' })}>
        <TableOptionsContext value={{ viewport: TEST_VIEWPORT }}>
          <GameTable />
        </TableOptionsContext>
      </GameContext>,
    )
    await act(async () => {})
    const question = must(document.querySelector('[data-decision="YesNo"] [data-slot="prompt-text"]'))
    expect(symbolsOf(question)).toEqual(['1'])
    expect(question.textContent).toContain('Pay {1}?')
  })

  it('draws the tax of a commander chip and the cost in a refusal', () => {
    const chips = render(
      <TaxChips
        chips={[
          {
            key: 1,
            text: 'Cast 2× · tax {4}',
            figure: '+4',
            name: 'Tymna',
            brief: '+4',
            words: 'Atraxa: tax 4 mana',
          },
        ]}
        density="line"
      />,
    )
    expect(symbolsOf(chips.container)).toEqual(['4'])
    const notice = render(
      <ServerNotice message="Needs {1}{R}: you have 1 mana available." onDismiss={() => {}} />,
    )
    expect(symbolsOf(notice.container)).toEqual(['1', 'R'])
  })
})
