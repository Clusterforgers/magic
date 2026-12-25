/** Made-up games for `/dev/games`: every kind of row the list draws, and three hundred of them. */
import type { MyGame, MyGameSeat } from '@/protocol/generated'

/** Text only the dev My games page holds; `devBuild.test.ts` checks that no production file contains it. */
export const GAMES_FIXTURE_MARKER = 'games-fixture'

/** The moment the ages count to, so the page looks the same every day. */
export const GAMES_NOW = Date.parse('2026-10-19T20:00:00Z')

/** A deck name of sixty letters, for the cut-off rules. */
export const LONG_DECK = 'A deck with a name that goes on until it is sixty letters...'

const seats = (...names: string[]): MyGameSeat[] =>
  names.map((name, index) => ({ seat: index + 1, name, user: name === '' ? null : name }))

const game = (index: number, over: Partial<MyGame>): MyGame => ({
  game: `dev-game-${index}`,
  seat: 0,
  name: 'Ada_L',
  status: 'finished',
  created_at: new Date(GAMES_NOW - index * 20 * 3_600_000).toISOString(),
  others: seats('Bo'),
  result: { Winner: 0 },
  reason: null,
  replay: true,
  deck: 'Mono-Red Burn',
  ...over,
})

/** One row of every kind: running, waiting, won, lost, drawn, without a replay, failed, a table of six with a long deck. */
export const FIXTURE_GAMES: readonly MyGame[] = [
  game(0, { status: 'running', result: null, others: seats('Bo', 'Cy', 'Dee'), deck: 'Atraxa Superfriends' }),
  game(1, { status: 'lobby', result: null, others: seats('Eli', '', '') }),
  game(2, {}),
  game(3, { result: { Winner: 2 }, others: seats('Bo', 'Cy', 'Dee'), deck: 'Atraxa Superfriends' }),
  game(4, { result: 'Draw' }),
  game(5, { result: { Winner: 1 }, replay: false }),
  game(6, { status: 'failed', result: null, reason: 'The cards of this game changed, so it cannot go on.' }),
  game(7, {
    others: seats('Bartholomew_Featherstonehaugh_3', 'Cy', 'Dee', 'Eli', 'Fay'),
    deck: LONG_DECK,
    result: { Winner: 1 },
  }),
]

/** `count` games, the fixture's rows first. */
export const manyGames = (count: number): MyGame[] => [
  ...FIXTURE_GAMES,
  ...Array.from({ length: Math.max(0, count - FIXTURE_GAMES.length) }, (_, more) =>
    game(more + FIXTURE_GAMES.length, {
      result: { Winner: more % 2 },
      others: seats(...['Bo', 'Cy', 'Dee'].slice(0, 1 + (more % 3))),
    }),
  ),
]
