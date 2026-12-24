/** The flows on the pages beside the table. `dev` pages are the real pages over made-up data, for what needs an account. */

const says = async (page, words) => (await page.getByText(words).filter({ visible: true }).count()) > 0
const checked = async (page, role, name) => {
  const control = page.getByRole(role, { name }).first()
  const states = await Promise.all(
    ['aria-checked', 'aria-selected', 'aria-pressed'].map((state) =>
      control.getAttribute(state).catch(() => null),
    ),
  )
  return states.includes('true')
}

export const SCREENS = [
  {
    id: 'create-game',
    goal: 'Start a new game to play with a friend.',
    asks: /game|play|join|create/i,
    weight: 3,
    path: '/',
    steps: ['link Create game', 'button Create game'],
    also: ['link Create*'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => says(page, /Waiting for players|Game created/),
  },
  {
    id: 'join-listed',
    goal: "Join Cy's game.",
    asks: /game|play|join|create/i,
    weight: 3,
    dev: true,
    path: '/dev/play',
    steps: ["button Join Cy's game*", 'css [role="dialog"] input = Ada', 'button Join game'],
    fewest: { clicks: 3, questions: 2 },
    done: ({ page }) => says(page, /full|taken|started/i),
  },
  {
    id: 'watch-game',
    goal: "Watch Gus's game without playing.",
    asks: /game|play|join|create|watch/i,
    weight: 1,
    dev: true,
    path: '/dev/play',
    steps: ["link Watch Gus's game"],
    fewest: { clicks: 1, questions: 1 },
    done: ({ url }) => url.pathname.startsWith('/watch/'),
  },
  {
    id: 'first-lesson',
    goal: 'You are new here. Start the first lesson.',
    asks: /learn|lesson|tutorial/i,
    weight: 1,
    path: '/learn',
    steps: ['button Start'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ url, page }) => url.pathname !== '/learn' || says(page, /Practice bot/),
  },
  {
    id: 'lobby-ready',
    goal: 'You have your deck. Tell the others you are ready to start.',
    asks: /ready|deck|wait|lobby/i,
    weight: 3,
    dev: true,
    path: '/dev/lobby',
    steps: ['button Ready'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => says(page, /^Not ready$/),
  },
  {
    id: 'lobby-deck',
    goal: 'Play the deck Mono Red Giants in this game.',
    asks: /ready|deck|wait|lobby/i,
    weight: 3,
    dev: true,
    path: '/dev/lobby',
    steps: ['css [data-deck-option="mono-red"]', 'button Use this deck'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => says(page, /Your deck is now Mono Red Giants|^Mono Red Giants, Normal/),
  },
  {
    id: 'lobby-private',
    goal: 'Make this game invite-only, so strangers cannot find it.',
    asks: /ready|deck|wait|lobby|find|listed|invite/i,
    weight: 1,
    dev: true,
    path: '/dev/lobby',
    steps: ['button Invite only'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => checked(page, 'button', 'Invite only'),
  },
  {
    id: 'precon-play',
    goal: 'Play the ready-made deck Arcane Wizardry.',
    asks: /deck|precon|play/i,
    weight: 2,
    dev: true,
    path: '/dev/precons',
    ways: [
      {
        name: 'a name, then the lobby',
        until: 'f0fcbfc7',
        steps: [
          'button Play Arcane Wizardry',
          'css [role="dialog"] input = Ada',
          'css [role="dialog"] button:text-is("Play")',
        ],
      },
      {
        name: 'the opponents are chosen before the game',
        since: 'f0fcbfc7',
        steps: ['button Play Arcane Wizardry', 'css [role="dialog"] input = Ada', 'button Start game'],
      },
    ],
    also: ['css main input'],
    fewest: { clicks: 3, questions: 2 },
    done: ({ page, url }) => url.pathname !== '/dev/precons' || says(page, /could not|refused|Copy|link/i),
  },
  {
    id: 'precon-find',
    goal: 'Find the ready-made deck Entropic Uprising by its name.',
    asks: /deck|precon|play|find|search/i,
    weight: 1,
    dev: true,
    path: '/dev/precons',
    steps: ['css main input = Entropic'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) =>
      !(await says(page, 'Tricky Terrain')) && (await says(page, 'Entropic Uprising')),
  },
  {
    id: 'deck-edit',
    goal: 'Change the cards of your deck Mono-Red Burn.',
    asks: /deck/i,
    weight: 2,
    dev: true,
    path: '/dev/decks',
    steps: ['link Edit Mono-Red Burn'],
    also: ['link Mono-Red Burn*', 'button Mono-Red Burn*'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ url }) => /^\/decks\/./.test(url.pathname),
  },
  {
    id: 'deck-delete',
    goal: 'Get rid of your deck Kitchen Table Elves.',
    asks: /deck/i,
    weight: 1,
    dev: true,
    path: '/dev/decks',
    ways: [
      {
        name: 'a button in the row',
        until: 'f0fcbfc7',
        steps: ['button Delete Kitchen Table Elves', 'button Delete deck'],
      },
      {
        name: 'a phone keeps it behind More',
        since: 'f0fcbfc7',
        steps: ['button Delete Kitchen Table Elves', 'button Delete deck'],
        touch: ['button More for Kitchen Table Elves', 'menuitem Delete*', 'button Delete deck'],
      },
    ],
    fewest: { clicks: 2, questions: 2 },
    done: async ({ page }) =>
      (await page.getByRole('link', { name: 'Edit Kitchen Table Elves' }).count()) === 0,
  },
  {
    id: 'deck-import',
    goal: 'You have copied a deck list from another site. Open the place where you paste it.',
    asks: /deck/i,
    weight: 2,
    dev: true,
    path: '/dev/decks',
    steps: ['button Import deck'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) => (await page.locator('textarea:visible').count()) > 0,
  },
  {
    id: 'builder-add',
    goal: 'Add the card Delver of Secrets to this deck.',
    asks: /deck|card/i,
    weight: 3,
    dev: true,
    path: '/dev/builder?deck=mixed',
    shows: 'tab Stats*',
    steps: ['css input[placeholder^="Search by name"] = Delver', 'button Add Delver of Secrets*'],
    fewest: { clicks: 2, questions: 2 },
    touch: [
      'button Search',
      'css input[placeholder^="Search by name"] = Delver',
      'button Add Delver of Secrets*',
    ],
    done: async ({ page }) =>
      (await says(page, /46 cards/)) || (await page.getByRole('button', { name: 'Deck 46' }).count()) > 0,
  },
  {
    id: 'builder-stats',
    goal: 'See how the mana costs of this deck are spread.',
    asks: /deck|card/i,
    weight: 1,
    dev: true,
    path: '/dev/builder?deck=mixed',
    shows: 'tab Stats*',
    steps: ['tab Stats*'],
    fewest: { clicks: 1, questions: 1 },
    done: ({ page }) => checked(page, 'tab', /^Stats/),
  },
  {
    id: 'replay-forward',
    goal: 'You are watching a finished game. Go one step forward.',
    asks: /replay|step|watch|game/i,
    weight: 1,
    dev: true,
    path: '/dev/replay?game=commander',
    shows: 'button Step forward',
    steps: ['button Step forward'],
    fewest: { clicks: 1, questions: 1 },
    done: async ({ page }) =>
      (await page
        .getByLabel('Step', { exact: true })
        .first()
        .inputValue()
        .catch(() => '0')) !== '0',
  },
]
