/**
 * How much mana there is and why (docs/ui-seat.md, Mana): tables whose lands make more than one, seen in the seat's
 * number, on the lands and in the payment. Shaped as the flows of `table.mjs`.
 */
import { bo, duel, gone, last, on, tapped } from './told.mjs'

/** The commit from which the seat's number is the mana that can be made and its list says from what. */
export const MANA_SAID = '4d5e4792d'

const CAST = /land|cast|play|main|mana/i
const PAY = 'button Confirm*'

/** The boss across, whose fight has every land make one more. */
const boss = {
  name: 'Skrix',
  life: 60,
  hand: ['Swamp*2'],
  battlefield: ['Swamp*3', 'Dregscape Zombie*2'],
  boss: { innate: 'skrix_brood_iii', modifier: 'overflowing_mana', relics: [] },
}
const shown = async (page, words) => (await page.getByText(words).filter({ visible: true }).count()) > 0

/** A Forest with a Wild Growth on it, beside two more lands. */
const enchanted = ['Forest', { card: 'Wild Growth', attached: [0, 0] }, 'Forest', 'Island']

export const MANA = [
  {
    id: 'mana-where',
    goal: 'Your three lands give more mana than three. Find out what gives the rest.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority'],
    table: duel({ hand: ['Craw Wurm', 'Doom Blade'], battlefield: ['Forest*3'] }, boss),
    ways: [
      {
        name: "the fight's modifier is read",
        until: MANA_SAID,
        steps: ['rest css [data-slot=boss-ability][data-kind=modifier]'],
        touch: ['css [data-slot=boss-ability][data-kind=modifier]'],
      },
      {
        name: "the seat's number says it",
        since: MANA_SAID,
        steps: ['rest css button[data-slot=mana-sources]'],
        touch: ['css button[data-slot=mana-sources]'],
      },
    ],
    fewest: { clicks: 0, questions: 0 },
    done: async ({ page }) =>
      (await shown(page, /one more mana of a type that land produced/)) &&
      (await shown(page, 'Overflowing Mana')),
  },
  {
    id: 'mana-doubled',
    goal: 'Cast Craw Wurm.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Craw Wurm', 'Serra Angel'], battlefield: ['Forest*3', 'Island'] }, boss),
    steps: ['hand Craw Wurm', PAY, 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Craw Wurm', 0).length === 1,
  },
  {
    id: 'mana-enchanted',
    goal: 'Cast Centaur Courser with two lands and keep your Island untapped.',
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'PayMana'],
    table: duel({ hand: ['Centaur Courser', 'Doom Blade'], battlefield: enchanted }, bo),
    steps: ['hand Centaur Courser', PAY, 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Centaur Courser', 0).length === 1 && !on(view, 'Island', 0).some(tapped),
  },
  {
    id: 'mana-changing',
    goal: "Cast Craw Wurm: Gaea's Cradle makes a green mana for each of your creatures.",
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'PayMana'],
    table: duel({
      hand: ['Craw Wurm', 'Doom Blade'],
      battlefield: ["Gaea's Cradle", 'Grizzly Bears*4', 'Forest*2', 'Island'],
    }),
    steps: ['hand Craw Wurm', PAY, 'pass'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ view }) => on(view, 'Craw Wurm', 0).length === 1,
  },
  {
    id: 'mana-left-over',
    goal: "Destroy Bo's Centaur Courser with Doom Blade.",
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Doom Blade', 'Craw Wurm'], battlefield: ['Swamp', 'Sol Ring', 'Azorius Chancery'] },
      bo,
    ),
    steps: ['hand Doom Blade', 'card Centaur Courser @1', PAY, 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'cost-raised',
    goal: "Destroy Bo's Centaur Courser with Doom Blade, which costs more than it says.",
    asks: CAST,
    weight: 2,
    kinds: ['Priority', 'ChooseTargets', 'PayMana'],
    table: duel(
      { hand: ['Doom Blade', 'Craw Wurm'], battlefield: ['Swamp*2', 'Island*2'] },
      { ...bo, battlefield: [...bo.battlefield, 'Thalia, Guardian of Thraben'] },
    ),
    steps: ['hand Doom Blade', 'card Centaur Courser @1', PAY, 'pass'],
    fewest: { clicks: 2, questions: 2 },
    done: ({ view }) => gone(view, 'Centaur Courser', 1),
  },
  {
    id: 'kickers-one-of-two',
    goal: 'Cast Stormscape Battlemage with as many of its kickers as your six lands pay for.',
    asks: CAST,
    weight: 1,
    kinds: ['Priority', 'ChooseCosts', 'PayMana'],
    table: duel(
      { hand: ['Stormscape Battlemage', 'Craw Wurm'], battlefield: ['Island*4', 'Plains', 'Swamp'] },
      bo,
    ),
    steps: ['hand Stormscape Battlemage', 'css [data-cost="0"]', 'button Cast with*', PAY, 'pass'],
    fewest: { clicks: 3, questions: 2 },
    done: ({ view, answers }) =>
      on(view, 'Stormscape Battlemage', 0).length === 1 && last(answers, 'ChooseCosts') !== undefined,
  },
]
