/** A session for a replay: nothing connects and every action is refused, since a finished game takes no answer. */
import type { Session } from '@/play/session'
import type { PlayStore } from '@/play/store'
import type { TableReaction } from '@/play/talk'

/** A session of a replay, with what the replay page makes its table hear. */
export interface ReplaySession extends Session {
  /** Shows a reaction somebody made at the step the table reached, as it was shown then. */
  react(reaction: TableReaction): void
}

/** A session over `store` that does nothing: the replay page alone writes the store and tells of the reactions. */
export function replaySession(store: PlayStore): ReplaySession {
  const no = () => false
  const listeners = new Set<(reaction: TableReaction) => void>()
  return {
    react: (reaction) => {
      for (const listener of listeners) listener(reaction)
    },
    onTableReaction: (listener) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    store,
    connect: () => undefined,
    disconnect: () => undefined,
    ready: no,
    notReady: no,
    answer: no,
    preview: no,
    manual: no,
    concede: no,
    setStop: no,
    setFullControl: no,
    setEndTurnByHand: no,
    setAutoChoices: no,
    autoYield: no,
    clearAutoYield: no,
    autoSkip: no,
    cancelAutoSkip: no,
    castWhenAsked: no,
    yieldUntil: no,
    cancelYield: no,
    takeBack: no,
    voteTakeBack: no,
    dismissTakeBackNotice: () => undefined,
    takeBackPass: no,
    goBack: no,
    dismissGoBackRefusal: () => undefined,
    voteGoBack: no,
    cancelGoBack: no,
    dismissGoBackNotice: () => undefined,
    chat: no,
    consult: no,
    watchFrom: no,
    hideHand: no,
    resync: no,
    clearDueLines: () => undefined,
    dismissNotice: () => store.setState({ notice: null }),
    dismissWorking: () => store.setState({ working: null }),
  }
}
