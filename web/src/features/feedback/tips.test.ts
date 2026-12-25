// Goal: texts as players write them, short and rambling, in good and in bad English, get the one tip that would help
// and most get none; a tip never names a fault of the writer; no text, however odd, breaks the rules or takes long.
import { describe, expect, it } from 'vitest'
import type { FeedbackKind } from '@/protocol/generated'
import { tipFor } from './tips'
import type { TipId } from './tips'

type Row = readonly [kind: FeedbackKind, first: string, second: string, tip: TipId | null]

const HELPED: readonly Row[] = [
  ['wrong', 'it doesnt work', '', 'which'],
  ['wrong', "It doesn't work.", '', 'which'],
  ['wrong', 'does not work', '', 'which'],
  ['wrong', 'game is broken', '', 'which'],
  ['wrong', 'the site is buggy', '', 'which'],
  ['wrong', 'is not working please fix', '', 'which'],
  ['wrong', 'IT IS BROKEN', '', 'which'],
  ['hard', 'the page is bad', '', 'which'],
  ['wrong', 'the card did nothing when i cast it', '', 'which_card'],
  ['wrong', 'My creature died but it has more toughness', '', 'which_card'],
  ['wrong', 'a card dont give me the mana', 'it give mana', 'which_card'],
  ['wrong', 'THE CREATURE CANNOT ATTACK', '', 'which_card'],
  ['wrong', 'the game crashed', '', 'before'],
  ['wrong', 'the game froze', '', 'before'],
  ['wrong', 'it wont let me cast it', '', 'which'],
  ['wrong', 'idk something weird with the planeswalker', '', 'which_card'],
  [
    'hard',
    'Join my friends table',
    'the link said table not found, also the chat button covers the Ready button',
    'two',
  ],
  ['wrong', 'The whole table froze and I had to reload', '', 'before'],
  ['wrong', 'my hand disappeared', 'to see my hand', 'before'],
  ['wrong', 'i got a black screen', '', 'before'],
  ['wrong', 'The undo button is grey. Also the chat is too small', '', 'two'],
  ['idea', '1. dark cards 2. bigger text', '', 'two'],
  ['idea', 'Show my wins. One more thing, let me sort decks', '', 'two'],
  ['hard', 'find the undo', 'it was hidden. Also the log is small', 'two'],
  ['wrong', 'https://magic.example/game/7f3c#a81bc81b', '', 'key'],
  ['idea', 'look at this /game/7f3c-11#seat', '', 'key'],
  ['wrong', 'cant join', '550e8400e29b41d4a716446655440000', 'key'],
  ['wrong', 'cant join token=abc', '', 'key'],
  ['idea', 'write me at ada@example.com', '', 'email'],
  [
    'wrong',
    'so i was playing with two friends and we had this really long game and at some point nobody knew any more whose turn it was and then we all waited for each other for ten minutes or so',
    'i would have liked that the game tells us in some way who it is waiting for, maybe with a sound or a light or something like that, I do not know',
    'long',
  ],
]

const LEFT_ALONE: readonly Row[] = [
  ['wrong', '', '', null],
  ['wrong', 'it', '', null],
  ['hard', 'Undo a land I tapped', 'I could not find the button', null],
  ['hard', 'find the undo button', 'it is hidden in the corner', null],
  ['idea', 'A sound when it is my turn', 'when I look at another tab', null],
  ['idea', 'let me see the card list bigger', '', null],
  ['idea', 'a card a day on the first page', '', null],
  ['wrong', 'Lightning Bolt did 2 damage', '3 damage', null],
  ['wrong', 'lightning bolt did 3 to my creature but it didnt die??', '', null],
  ['wrong', 'doubling season only made 1 token not 2', '', null],
  ['wrong', 'disconected and when i come back my hand was gone', '', null],
  ['hard', 'evrything is hard im new', '', null],
  ['wrong', 'The creature Hill Giant could not block', '', null],
  ['wrong', 'the card "opt" let me draw twice', '', null],
  ['wrong', 'The game froze after I pressed Pass', 'my turn to end', null],
  ['wrong', 'it crash when i open my deck', '', null],
  ['wrong', 'the card picture is blurry', '', null],
  ['wrong', 'The card search shows no result for goblins', '', null],
  ['wrong', 'chat text overlap the log on phone', 'not overlap', null],
  ['wrong', 'Der Knopf zum Rückgängigmachen fehlt', '', null],
  ['wrong', 'カードが動かない', '', null],
  ['wrong', 'Мой ход пропал', '', null],
  ['hard', 'I also could not read the timer', '', null],
  ['idea', 'also show the graveyard count', '', null],
  ['idea', 'Decks from version 2.1 should still open', '', null],
  ['wrong', 'My friend was player 1. and I was 2nd but the list said else', '', null],
  ['hard', 'choose blockers', 'the arrows were on top of each other', null],
  ['wrong', '😀😀😀😀😀😀😀😀😀😀😀😀', '', null],
]

describe('the tip for a text', () => {
  it.each(HELPED)('%s: "%s" / "%s" gets %s', (kind, first, second, tip) => {
    expect(tipFor(kind, first, second)?.id).toBe(tip)
  })

  it.each(LEFT_ALONE)('%s: "%s" / "%s" is left alone', (kind, first, second) => {
    expect(tipFor(kind, first, second)).toBeNull()
  })

  it('never calls anything stupid, wrong or forbidden, and is short', () => {
    for (const [kind, first, second] of HELPED) {
      const text = tipFor(kind, first, second)?.text ?? ''
      expect(text).not.toMatch(/stupid|forbidden|not allowed|wrong|bad|must|invalid/i)
      expect(text.length).toBeLessThanOrEqual(80)
    }
  })

  it('answers a hostile text at once', () => {
    const texts = [
      'a '.repeat(100),
      '1. '.repeat(70),
      'not '.repeat(50),
      "it isn't ".repeat(22),
      '. also'.repeat(33),
      'a@'.repeat(100),
      'f'.repeat(31),
    ]
    const started = performance.now()
    for (const text of texts) for (const kind of ['wrong', 'hard', 'idea'] as const) tipFor(kind, text, text)
    expect(performance.now() - started).toBeLessThan(200)
  })
})
