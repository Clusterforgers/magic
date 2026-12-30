import { useEffect, useState } from 'react'
import { GameContext } from '@/features/game/gameContext'
import type { GameContextValue } from '@/features/game/gameContext'
import { GameTable } from '@/features/table/GameTable'
import { TableOptionsContext } from '@/features/table/tableOptions'
import { withWholeObjects } from '@/net/alike'
import { asShown } from '@/play/jointly'
import { createPlayStore } from '@/play/store'
import type { AskingView, Decision, StateView } from '@/protocol/generated'
import { fixtureLookup, fixtureSession, fixtureState } from './devGame'
import type { Fixture } from './fixture'

/** One question of a real card as `question_words asks` writes it. */
export interface AskRecord {
  decision: Decision
  asking?: AskingView | null
  state: StateView
}

/** The event that brings the page a question; its detail is an `AskRecord` with a number of its own. */
export const ASK_EVENT = 'dev-ask'

/** The seats' names, as the other development tables call them. */
const NAMES = ['Ana', 'Bo', 'Cy', 'Dee']

/** The game a recorded question is drawn in, before its first answer. */
export function askGame(id: number, { decision, asking, state: sent }: AskRecord): GameContextValue {
  // A record says what the server sends, so an object like an earlier one is written out as the connection does.
  const state = withWholeObjects(sent) as StateView
  const fixture: Fixture = {
    view: state,
    log: [],
    chat: [],
    names: state.players.map((_, seat) => NAMES[seat] ?? `Seat ${seat + 1}`),
  }
  const store = createPlayStore()
  const told = asking ?? undefined
  store.setState(
    fixtureState(fixture, {
      id,
      ...asShown(decision, told),
      ...(told === undefined ? {} : { asking: told }),
    }),
  )
  return { game: 'dev-asks', session: fixtureSession(store), lookup: fixtureLookup(fixture) }
}

/**
 * The real table at a question of a real card, one after the other as the page is sent them (`web/bench/asks.mjs`), so
 * that what a question says is read off the page a player sees.
 */
export function DevAsks() {
  const [asked, setAsked] = useState<{ id: number; game: GameContextValue } | null>(null)
  useEffect(() => {
    const onAsk = (event: Event): void => {
      const { id, record } = (event as CustomEvent<{ id: number; record: AskRecord }>).detail
      setAsked({ id, game: askGame(id, record) })
    }
    document.addEventListener(ASK_EVENT, onAsk)
    document.documentElement.dataset.asks = 'ready'
    return () => document.removeEventListener(ASK_EVENT, onAsk)
  }, [])
  if (asked === null) return null
  return (
    <GameContext key={asked.id} value={asked.game}>
      <TableOptionsContext value={{}}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>
  )
}
