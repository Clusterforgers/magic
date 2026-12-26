/**
 * Cards that offer more than can be paid for (docs/ui-design.md, Each kind): what cannot be chosen is seen, and what
 * can takes one press. Shaped as the flows of `table.mjs`.
 */
import { bo, duel, gone, on, tapped } from './told.mjs'

/** The commit from which a card shows the options that cannot be chosen now. */
export const ALL_SHOWN = '49ddfc89c'

const CAST = /land|cast|play|main/i
const PAY = 'button Confirm*'

export const OPTIONS = [
  {
    id: 'kicker-short',
    goal: "Kill Bo's Silvercoat Lion with Burst Lightning. You have only two Mountains.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseCosts', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Burst Lightning', 'Craw Wurm'], battlefield: ['Mountain*2'] },
      { battlefield: ['Plains*5', 'Silvercoat Lion'] },
    ),
    ways: [
      {
        name: 'the kicker is not mentioned',
        until: ALL_SHOWN,
        steps: ['hand Burst Lightning', 'card Silvercoat Lion @1', PAY, 'pass'],
      },
      {
        name: 'the kicker stands with what it lacks',
        since: ALL_SHOWN,
        steps: ['hand Burst Lightning', 'row Without kicker', 'card Silvercoat Lion @1', PAY, 'pass'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Silvercoat Lion', 1),
  },
  {
    id: 'way-short',
    goal: "Return Bo's Centaur Courser to their hand with Cyclonic Rift. You have only two Islands.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseOption', 'ChooseTargets', 'PayMana'],
    table: duel({ hand: ['Cyclonic Rift', 'Craw Wurm'], battlefield: ['Island*2'] }, bo),
    ways: [
      {
        name: 'the overload is not mentioned',
        until: ALL_SHOWN,
        steps: ['hand Cyclonic Rift', 'card Centaur Courser @1', PAY, 'pass'],
      },
      {
        name: 'the overload stands with what it lacks',
        since: ALL_SHOWN,
        steps: [
          'hand Cyclonic Rift',
          'css [data-slot=option-list] button',
          'card Centaur Courser @1',
          PAY,
          'pass',
        ],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'evoke-only',
    goal: "Destroy Bo's Centaur Courser with Shriekmaw. You have only two Swamps.",
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseOption', 'PayMana', 'OrderTriggers', 'ChooseTargets'],
    table: duel({ hand: ['Shriekmaw', 'Craw Wurm'], battlefield: ['Swamp*2'] }, bo),
    ways: [
      {
        name: 'evoked without a word',
        until: ALL_SHOWN,
        steps: ['hand Shriekmaw', PAY, 'button Confirm order', 'card Centaur Courser @1', 'pass'],
      },
      {
        name: 'the evoke is the way that can be paid',
        since: ALL_SHOWN,
        steps: [
          'hand Shriekmaw',
          'css [data-slot=option-list] button',
          PAY,
          'button Confirm order',
          'card Centaur Courser @1',
          'pass',
        ],
      },
    ],
    fewest: { clicks: 3, questions: 3 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'cycling-only',
    goal: 'Cycle Airship Crash. You have only two Forests.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Airship Crash', 'Craw Wurm'], battlefield: ['Forest*2'] }, bo),
    ways: [
      {
        name: 'cycled by the press on the card',
        until: ALL_SHOWN,
        steps: ['hand Airship Crash', PAY, 'pass'],
      },
      {
        name: 'the cast stands with what it lacks',
        since: ALL_SHOWN,
        steps: [
          'hand Airship Crash',
          'css [data-slot=ability-chooser] [role=menuitem]:not([aria-disabled=true])',
          PAY,
          'pass',
        ],
      },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Forest', 0).every(tapped),
  },
]
