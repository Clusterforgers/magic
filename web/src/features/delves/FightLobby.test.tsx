// Goal: the waiting room of a boss fight goes on with the keyboard: who comes to it alone, with a bot ally or with a friend has the focus on the way on once the room stands there.
import { screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import type { GameContextValue } from '@/features/game/gameContext'
import { createSession } from '@/play/session'
import { renderInRouter } from '@/test-utils/router'
import { delveView, fakeDelves, hero } from './fakeDelves'
import { FightLobby } from './FightLobby'

const PARTIES = [
  ['alone', [hero()]],
  ['with a bot ally', [hero(), hero({ name: 'Bot', user: null, bot: 'Normal' })]],
  ['with a friend', [hero(), hero({ name: 'Bo', user: 'u1' })]],
] as const

const room = (heroes: (typeof PARTIES)[number][1]) => {
  const game: GameContextValue = {
    game: 'g1',
    session: createSession({ game: 'g1', name: 'test' }),
    lookup: { game: null, missing: false, failed: false },
  }
  return (
    <GameContext value={game}>
      <FightLobby delve="d1" client={fakeDelves(delveView({}, { heroes: [...heroes] }))} />
    </GameContext>
  )
}

describe('the focus in the waiting room', () => {
  it.each(PARTIES)('is on the way on for a hero %s', async (_who, heroes) => {
    await renderInRouter(room(heroes))
    expect(await screen.findByRole('button', { name: /ready/i })).toHaveFocus()
  })
})
