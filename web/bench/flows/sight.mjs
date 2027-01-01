/**
 * Questions a fresh reader is asked to answer at first sight (docs/ui-measure.md, Moments), played to their end. Shaped as
 * the flows of `table.mjs`.
 */
import { attackSeat, castAt } from '../lib/table.mjs'
import { bo, duel, last, life, on } from './told.mjs'

/** The commit from which equal triggers of equal cards ask for no order. */
const EQUAL_UNASKED = '24caf50a6'

/** The commit from which one answer stands for equal triggers that ask the same. */
const ONE_ANSWER = '4b2224198'

/** From here a seat whose only answer is a draw that waits is not stopped at another's object. */
const DRAW_WAITS = 'd5d92466a'

const PAY = 'button Confirm payment'
const CAST = /land|cast|play|main/i
// A flow is checked in the view of a seat across, which sees no hand but yours by its count.
const inYard = (view, name) => view.objects.some((one) => one.name === name && one.zone?.Graveyard === 0)

/** Four seats of which Bo has `theirs`. */
const pod = (you, theirs, rest = {}) => ({
  seats: [
    you,
    { hand: ['Forest'], battlefield: ['Forest*2'], ...theirs },
    { hand: ['Forest'], battlefield: ['Forest*2', 'Grizzly Bears'] },
    { hand: ['Forest'], battlefield: ['Forest*2'] },
  ],
  ...rest,
})

/** The commit from which another's attack on somebody else asks a seat once, at the blocks. */
const ASKED_ONCE = '5a953fb7c'

export const SIGHT = [
  {
    id: 'two-studies',
    goal: 'You have two Rhystic Studies and Bo casts Craw Wurm without paying for them. Draw both cards.',
    asks: /order|draw/i,
    weight: 2,
    kinds: ['OrderTriggers', 'YesNo'],
    table: pod(
      { hand: ['Serra Angel'], battlefield: ['Island*3', 'Rhystic Study*2'], library: ['Plains*20'] },
      { hand: ['Craw Wurm'], battlefield: ['Forest*6'] },
      { at: [5, 1, 'Main1'] },
    ),
    across: { 1: castAt('Craw Wurm') },
    ways: [
      {
        name: 'their order first',
        until: EQUAL_UNASKED,
        steps: ['button Confirm*', 'css [data-answer=yes]', 'css [data-answer=yes]'],
      },
      {
        name: 'nothing to order',
        since: EQUAL_UNASKED,
        until: ONE_ANSWER,
        steps: ['css [data-answer=yes]', 'css [data-answer=yes]'],
      },
      { name: 'one answer for both', since: ONE_ANSWER, steps: ['css [data-answer=yes]'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    // Two cards drawn, by the count the seats across see, and nothing left to answer.
    done: ({ view }) => view.players.find((one) => one.seat === 0)?.hand.count >= 3,
  },
  {
    id: 'died-and-asks',
    goal: 'Bo destroyed your Goblin Arsonist. Let its trigger deal 1 damage to Bo.',
    asks: /arsonist|damage|target/i,
    weight: 2,
    kinds: ['ChooseTargets', 'YesNo'],
    table: pod(
      { hand: ['Serra Angel'], battlefield: ['Mountain*4', 'Goblin Arsonist'] },
      { hand: ['Lightning Bolt'], battlefield: ['Mountain*4'] },
      { at: [5, 1, 'Main1'] },
    ),
    across: { 1: castAt('Lightning Bolt', 'Goblin Arsonist') },
    lead: { until: { kind: 'ChooseTargets' } },
    steps: ['player 1', 'css [data-answer=yes]'],
    also: ['css [role=group][aria-label=Players] button >> nth=0'],
    touch: ['button Bo*', 'css [data-answer=yes]'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => life(view, 1) === 19,
  },
  {
    id: 'their-attack',
    goal: 'Another player attacks. Do nothing about it and let the game go on.',
    asks: /attack/i,
    weight: 3,
    kinds: ['Priority'],
    table: {
      at: [6, 2, 'BeginCombat'],
      seats: [
        { hand: ['Lightning Bolt', 'Serra Angel'], battlefield: ['Mountain*4', 'Hill Giant'] },
        { hand: ['Forest'], battlefield: ['Forest*4', 'Grizzly Bears'] },
        { hand: ['Island'], battlefield: ['Plains*5', 'Serra Angel', 'Silvercoat Lion'] },
        { hand: ['Swamp'], battlefield: ['Swamp*4', 'Goblin Piker'] },
      ],
    },
    across: { 2: [attackSeat(1)] },
    lead: { until: { kind: 'Priority', step: ['DeclareAttackers', 'DeclareBlockers'] } },
    ways: [
      {
        name: 'asked at the attack and at the blocks',
        until: ASKED_ONCE,
        steps: ['button Continue', 'button Continue'],
      },
      { name: 'asked once, at the blocks', since: ASKED_ONCE, steps: ['button Next: *'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => life(view, 1) < 20,
  },
  {
    id: 'waiting-draw',
    goal: 'Play your Island on your own turn.',
    asks: /resolve|respond|draw|wait|land|play/i,
    weight: 3,
    kinds: ['Priority'],
    table: duel(
      { hand: ['Island', 'Serra Angel'], battlefield: ['Island*3', 'Mind Stone'] },
      { hand: ['Grizzly Bears*3'], battlefield: ['Forest*6'] },
      { at: [6, 1, 'Main1'] },
    ),
    across: { 1: Array(3).fill(castAt('Grizzly Bears')).flat() },
    comes: 15_000,
    ways: [
      {
        name: 'each creature is let resolve',
        until: DRAW_WAITS,
        steps: ['button Resolve', 'button Resolve', 'button Resolve', 'hand Island'],
      },
      { name: 'a draw that waits stops nobody', since: DRAW_WAITS, steps: ['hand Island'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Island', 0).length === 4,
  },
  {
    id: 'scry-two',
    goal: 'Cast Preordain. Put the Swamp on the bottom of your library and draw Serra Angel.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'Scry'],
    table: duel({
      hand: ['Preordain', 'Plains'],
      battlefield: ['Island*3', 'Plains*2'],
      library: ['Swamp', 'Serra Angel', 'Plains*10'],
    }),
    steps: ['hand Preordain', PAY, 'button Send Swamp*', 'button Confirm*'],
    fewest: { clicks: 3, questions: 2 },
    done: ({ answers }) => ['top', 'bottom'].every((pile) => last(answers, 'Scry')?.[pile]?.length === 1),
  },
  {
    id: 'surveil-one',
    goal: 'Cast Notion Rain. Put Craw Wurm into your graveyard and keep the Island.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'ChooseCards'],
    table: duel({
      hand: ['Notion Rain', 'Plains'],
      battlefield: ['Island*2', 'Swamp*2'],
      library: ['Craw Wurm', 'Island', 'Plains*10'],
    }),
    steps: ['hand Notion Rain', PAY, 'pick Craw Wurm', 'button Confirm*'],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view }) => inYard(view, 'Craw Wurm') && !inYard(view, 'Island'),
  },
  {
    id: 'take-a-pile',
    goal: 'Cast Fact or Fiction, let Bo split the cards and take the pile with Serra Angel in it.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana', 'ChooseOption', 'YesNo'],
    table: pod(
      {
        hand: ['Fact or Fiction'],
        battlefield: ['Island*4'],
        library: ['Lightning Bolt', 'Craw Wurm', 'Serra Angel', 'Island*2', 'Plains*10'],
      },
      {},
    ),
    across: {
      1: [{ on: 'ChooseCards', answer: ({ from }) => ({ ChooseCards: from.slice(0, 2) }) }],
    },
    steps: ['hand Fact or Fiction', PAY, 'button Bo*', 'css [data-answer]:has-text("Serra Angel")'],
    fewest: { clicks: 4, questions: 3 },
    done: ({ view }) => inYard(view, 'Island') && !inYard(view, 'Serra Angel'),
  },
  {
    id: 'pay-for-a-study',
    goal: 'Cast Grizzly Bears and pay for Rhystic Study, so that Bo draws nothing.',
    asks: CAST,
    weight: 3,
    kinds: ['Priority', 'PayMana', 'YesNo'],
    table: pod(
      { hand: ['Grizzly Bears', 'Craw Wurm'], battlefield: ['Forest*5'] },
      { battlefield: ['Island*5', 'Rhystic Study'] },
    ),
    steps: ['hand Grizzly Bears', PAY, 'css [data-answer=yes]', PAY],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view, answers }) => last(answers, 'YesNo') === true && on(view, 'Forest', 0).length === 5,
  },
  {
    id: 'may-of-an-ability',
    goal: 'Cast Reclamation Sage and leave your own Sol Ring alone, the only artifact there is.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana', 'YesNo'],
    table: duel({ hand: ['Reclamation Sage'], battlefield: ['Forest*3', 'Sol Ring'] }, bo),
    steps: ['hand Reclamation Sage', `owed ${PAY}`, 'css [data-answer=no]'],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => on(view, 'Reclamation Sage', 0).length === 1 && on(view, 'Sol Ring', 0).length === 1,
  },
]
