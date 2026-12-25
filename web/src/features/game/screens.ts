/**
 * The screens of the game page, each loading apart from the page: the page is small, so its socket opens while the
 * table's code is still on its way.
 */
import type { ComponentProps } from 'react'
import { lazyPart } from '@/features/table/lazyPart'
import type { FightEnd } from '@/features/delves/FightEnd'
import type { FightLobby } from '@/features/delves/FightLobby'
import type { LessonHost } from '@/features/learn/LessonHost'
import type { GameOver } from './GameOver'
import type { Lobby } from './Lobby'

/** The table, or its look back once the game is over. */
export const TABLE = lazyPart<object>(() =>
  import('@/features/table/GameTable').then((module) => module.GameTable),
)
/** The waiting room of a game. */
export const LOBBY = lazyPart<ComponentProps<typeof Lobby>>(() =>
  import('./Lobby').then((module) => module.Lobby),
)
/** The result page. */
export const GAME_OVER = lazyPart<ComponentProps<typeof GameOver>>(() =>
  import('./GameOver').then((module) => module.GameOver),
)
/** The waiting room of a boss fight. */
export const FIGHT_LOBBY = lazyPart<ComponentProps<typeof FightLobby>>(() =>
  import('@/features/delves/FightLobby').then((module) => module.FightLobby),
)
/** The end of a boss fight, over its final table. */
export const FIGHT_END = lazyPart<ComponentProps<typeof FightEnd>>(() =>
  import('@/features/delves/FightEnd').then((module) => module.FightEnd),
)
/** The coach of a lesson. */
export const LESSON = lazyPart<ComponentProps<typeof LessonHost>>(() =>
  import('@/features/learn/LessonHost').then((module) => module.LessonHost),
)

/** Loads the code of every screen. */
export function loadScreens(): Promise<unknown> {
  return Promise.all([TABLE, LOBBY, GAME_OVER, FIGHT_LOBBY, FIGHT_END, LESSON].map((screen) => screen.load()))
}
