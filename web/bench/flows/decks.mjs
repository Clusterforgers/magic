/**
 * The ways from an idea to a deck ready to play (research/decks.md): a marked deck mended, a commander chosen, lands
 * counted, a precon made one's own and a list that was pasted and closed. Each flow lists every path with the commit
 * that brought it; a version is measured by the best it has.
 */

/** The commit that brought the answers beside the issues, the number of copies typed, a precon's own deck and the kept list. */
const ANSWERS = '32682243d'

const says = async (page, words) => (await page.getByText(words).filter({ visible: true }).count()) > 0

/** Whether the deck holds `count` copies of `name`: a field that takes the number, else what the counter calls itself. */
const holds = async (page, name, count) => {
  const field = page.locator(`input[aria-label="Copies of ${name}"]`).first()
  if ((await field.count()) > 0) return (await field.inputValue()) === String(count)
  return (await page.locator(`[aria-label^="${name}: ${count} in "]`).count()) > 0
}

const LIST = '4 Lightning Bolt|4 Goblin Guide|20 Mountain'

/** The flows of the way to a deck. */
export const DECKS = [
  {
    id: 'deck-one-leader',
    goal: 'Two cards lead this deck and they cannot do it together. Let Krenko, Mob Boss lead it alone.',
    asks: /deck|commander/i,
    weight: 2,
    dev: true,
    path: '/dev/builder?deck=refused',
    shows: 'tab Stats*',
    ways: [
      { name: 'the bin', steps: ['button Remove Goblin Guide from the command zone'] },
      { name: 'the answer beside the issue', since: ANSWERS, steps: ['button Lead with Krenko, Mob Boss'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.locator('[data-commander]').count()) === 1,
  },
  {
    id: 'deck-banned',
    goal: 'The deck check says that Black Lotus is banned. Take it out of the deck.',
    asks: /deck/i,
    weight: 2,
    dev: true,
    path: '/dev/builder?deck=mixed',
    shows: 'tab Stats*',
    ways: [
      { name: 'the card in the deck', steps: ['button Remove one Black Lotus'] },
      { name: 'the answer beside the issue', since: ANSWERS, steps: ['button Remove Black Lotus'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => !(await says(page, /Black Lotus is banned/)),
  },
  {
    id: 'deck-copies',
    goal: 'The deck check says that only one Lightning Bolt is allowed. Mend it.',
    asks: /deck/i,
    weight: 2,
    dev: true,
    path: '/dev/builder?deck=mixed',
    shows: 'tab Stats*',
    ways: [
      {
        name: 'one at a time',
        steps: [
          'button Remove one Lightning Bolt',
          'button Remove one Lightning Bolt',
          'button Remove one Lightning Bolt',
        ],
      },
      { name: 'the answer beside the issue', since: ANSWERS, steps: ['button Keep one copy'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => !(await says(page, /Lightning Bolt: \d+ copies/)),
  },
  {
    id: 'deck-lands',
    goal: 'This deck has 94 Mountains. Make them 84, so that ten other cards fit in.',
    asks: /deck/i,
    weight: 3,
    dev: true,
    path: '/dev/builder?deck=manual',
    shows: 'tab Stats*',
    ways: [
      { name: 'one at a time', steps: Array.from({ length: 10 }, () => 'button Remove one Mountain') },
      { name: 'the number typed', since: ANSWERS, steps: ['field Copies of Mountain = 84', 'key Enter'] },
    ],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => holds(page, 'Mountain', 84),
  },
  {
    id: 'deck-from-precon',
    goal: 'You like the precon Vampiric Bloodlust and want to change some of its cards. Open it as a deck of yours.',
    asks: /precon/i,
    weight: 2,
    path: '/precons',
    account: {},
    ways: [
      {
        name: 'changed in its window',
        since: ANSWERS,
        steps: ['button Details of Vampiric Bloodlust', 'button Change cards'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: ({ url }) => /^\/decks\/./.test(url.pathname),
  },
  {
    id: 'deck-paste-closed',
    goal: 'You pasted a deck list and closed the window by mistake. Bring the list in and save it.',
    asks: /deck/i,
    weight: 1,
    path: '/decks',
    account: {},
    before: ['button Import deck', `css #import-text << ${LIST}`, 'button Close'],
    ways: [
      {
        name: 'pasted again',
        steps: ['button Import deck', `css #import-text << ${LIST}`, 'button Save deck'],
      },
      {
        name: 'the list still there',
        since: ANSWERS,
        steps: ['button Import deck', 'button Read list', 'button Save deck'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: async ({ page, url }) =>
      /^\/decks\/./.test(url.pathname) ||
      (await page.getByRole('button', { name: 'Play this deck' }).count()) > 0,
  },
]
