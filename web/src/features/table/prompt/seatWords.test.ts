/** Goal: a question calls every player by the name the table gives them, in its words and in its answers, and stays the very same object where it names nobody. */
import { describe, expect, it } from 'vitest'
import type { Decision } from '@/protocol/generated'
import { askingNamed, decisionNamed, withSeatNames } from './seatWords'

const name = (seat: number): string => ['Ana', 'Bo', 'Cy', 'Dee'][seat] ?? '?'

describe('players in the words of a question', () => {
  it.each([
    ['Have seat 2 lose 1 life?', 'Have Bo lose 1 life?'],
    ["Look at seat 4's hand?", "Look at Dee's hand?"],
    [
      'Choose a permanent of seat 1 that seat 3 gains control of.',
      'Choose a permanent of Ana that Cy gains control of.',
    ],
    ['Take a seat?', 'Take a seat?'],
  ])('"%s" is "%s"', (text, expected) => {
    expect(withSeatNames(text, name)).toBe(expected)
  })

  it('names them in the question and in both answers', () => {
    const asking = { name: 'A', question: 'Let seat 2 draw?', yes: 'Let seat 2 draw', no: 'Pay for seat 3' }
    expect(askingNamed(asking, name)).toMatchObject({
      question: 'Let Bo draw?',
      yes: 'Let Bo draw',
      no: 'Pay for Cy',
    })
  })

  it('keeps what names nobody as it is', () => {
    const asking = { name: 'A', question: 'Draw a card?' }
    expect(askingNamed(asking, name)).toBe(asking)
    const decision = { player: 0, kind: { YesNo: { source: 1, text: 'Draw a card?' } } } as Decision
    expect(decisionNamed(decision, name)).toBe(decision)
    const named = { player: 0, kind: { YesNo: { source: 1, text: 'Let seat 2 draw?' } } } as Decision
    expect(decisionNamed(named, name).kind).toEqual({ YesNo: { source: 1, text: 'Let Bo draw?' } })
  })

  it('names them in the options of a list', () => {
    const options = [{ Label: 'Counters on seat 2' }, { Player: 1 }, { Label: 'None' }]
    const decision = {
      player: 0,
      kind: { ChooseOption: { source: 1, text: 'Choose one.', options } },
    } as unknown as Decision
    expect(decisionNamed(decision, name).kind).toEqual({
      ChooseOption: {
        source: 1,
        text: 'Choose one.',
        options: [{ Label: 'Counters on Bo' }, { Player: 1 }, { Label: 'None' }],
      },
    })
  })
})
