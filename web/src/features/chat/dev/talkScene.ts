/** Fills the chat of a development page, so it can be looked at without a server and other people. */
import { useEffect } from 'react'
import type { Session } from '@/play/session'
import { MEDIA } from '../gif/media'
import type { PlayStore } from '@/play/store'
import { appendChat, callsSelf, sameWho, watchedPeople, withReactions } from '@/play/talk'
import type { ChatLine, TableReaction } from '@/play/talk'
import type { ChatGif, ChatPerson, WatcherView } from '@/protocol/generated'

/** Two people who watch the fixture game; the second is shown somebody's hand. */
const LISTED: WatcherView[] = [
  { name: 'Mira', number: 0 },
  { name: 'Tom', number: 1, side: 0, sees_hands: true },
]
const WATCHERS = watchedPeople(LISTED)

/** The scene's lines: a speaker (a seat, or a watcher as `w0`) and what they say. */
const ROOM: readonly (readonly [number | 'w0' | 'w1', string])[] = [
  [1, 'Attacking with the whole squad.'],
  ['w0', 'That is a lot of soldiers.'],
  [0, 'I have a response.'],
  ['w1', 'Nobody expected that!'],
  [1, 'Go on then.'],
]

const LONG: readonly (readonly [number | 'w0' | 'w1', string])[] = [
  ['w0', 'https://example.org/a-very-long-address-without-a-single-space-in-it-that-has-to-break-somewhere'],
  [
    1,
    'A longer thought about the board that runs over several lines, as people do write now and then at a table.',
  ],
]

/** What the players say in the scene `say`. */
const SAID = [
  'Is anybody going to stop that?',
  'No responses from me, go ahead and take your damage.',
  'Pass :)',
]

function personOf(who: number | 'w0' | 'w1', names: (seat: number) => string): ChatPerson {
  if (who === 'w0' || who === 'w1') return WATCHERS[who === 'w0' ? 0 : 1]!
  return { who: { Seat: who }, name: names(who) }
}

function linesOf(said: typeof ROOM, seats: number, names: (seat: number) => string): ChatLine[] {
  return said.map(([who, text], index) => {
    if (who === 'w0' || who === 'w1') {
      const number = who === 'w0' ? 0 : 1
      return { line: index + 1, from: seats + number, by: WATCHERS[number], text } as ChatLine
    }
    return { line: index + 1, from: who, by: { who: { Seat: who }, name: names(who) }, text }
  })
}

/** Reactions to the scene's lines, by the number of the line. */
const REACTED: readonly (readonly [number, string, readonly (number | 'w0' | 'w1')[]])[] = [
  [1, '😮', [0, 'w0', 'w1']],
  [1, '👏', [2]],
  [4, '😂', [0, 1]],
]

/** What the page's session can do with reactions and GIFs here: the answer of a server, at once. */
export function devReactions(
  store: PlayStore,
): Pick<Session, 'reactToLine' | 'reactToTable' | 'onTableReaction' | 'sendGif'> {
  const listeners = new Set<(reaction: TableReaction) => void>()
  const me = (): ChatPerson => {
    const { seat, chatSelf } = store.getState()
    return { who: chatSelf === null ? { Seat: seat ?? 0 } : { Watcher: chatSelf }, name: 'You' }
  }
  return {
    sendGif(gif) {
      hear(store, me(), '', undefined, gif)
      return true
    },
    reactToLine(line, emoji, on) {
      const by = me()
      store.setState(({ chatReactions }) => {
        const before = chatReactions.get(line) ?? []
        const others = before.map((each) =>
          each.emoji === emoji
            ? { emoji, by: each.by.filter((person) => !sameWho(person.who, by.who)) }
            : each,
        )
        const known = others.some((each) => each.emoji === emoji)
        const after = !on
          ? others
          : known
            ? others.map((each) => (each.emoji === emoji ? { emoji, by: [...each.by, by] } : each))
            : [...others, { emoji, by: [by] }]
        return {
          chatReactions: withReactions(
            chatReactions,
            line,
            after.filter((each) => each.by.length > 0),
          ),
        }
      })
      return true
    },
    reactToTable(emoji, about) {
      for (const listener of listeners) listener({ emoji, by: me(), about })
      return true
    },
    onTableReaction(listener) {
      listeners.add(listener)
      const show = (event: Event): void => listener((event as CustomEvent<TableReaction>).detail)
      window.addEventListener('dev-reaction', show)
      return () => {
        listeners.delete(listener)
        window.removeEventListener('dev-reaction', show)
      }
    },
  }
}

/** A line said by `who`, as it comes from the server. */
function hear(store: PlayStore, person: ChatPerson, text: string, calls?: ChatPerson[], gif?: ChatGif): void {
  store.setState((state) => {
    const from = person.who !== 'Gone' && 'Seat' in person.who ? person.who.Seat : (state.seatCount ?? 4)
    const line: ChatLine = {
      line: (state.chat.at(-1)?.line ?? 0) + 1,
      from,
      by: person,
      text,
      ...(calls === undefined ? {} : { calls }),
      ...(gif === undefined ? {} : { gif }),
    }
    const called = callsSelf(line, { seat: state.seat, watcher: state.chatSelf })
    return { chat: appendChat(state.chat, line), ...(called ? { chatCalled: line } : {}) }
  })
}

/** Puts the scene `talk` names into the chat: `room`, `long` (also long lines), `watch` (this page watches), `refused`, `gif` (a GIF and a key of no service),
 * `react` (reactions to the lines), and after a moment `say` (everybody says a line), `call` (somebody calls this page)
 * or `burst` (everybody reacts to the table, over and over). */
export function useDevTalk(session: Session, talk: string | undefined): void {
  useEffect(() => {
    if (talk === undefined) return undefined
    const parts = new Set(talk.split('.'))
    const { store } = session
    const { lobby, seatCount } = store.getState()
    const seats = seatCount ?? 4
    const name = (seat: number): string =>
      lobby?.seats.find((entry) => entry.seat === seat)?.name ?? ['Ada', 'Bo', 'Cy', 'Dee'][seat] ?? ''
    store.setState({
      chat: linesOf(parts.has('long') ? [...ROOM, ...LONG] : ROOM, seats, name),
      watchers: LISTED,
      ...(parts.has('watch') ? { chatSelf: 0 } : {}),
      ...(parts.has('react')
        ? {
            chatReactions: new Map(
              [1, 4].map((line) => [
                line,
                REACTED.filter(([at]) => at === line).map(([, emoji, by]) => ({
                  emoji,
                  by: by.map((who) => personOf(who, name)),
                })),
              ]),
            ),
          }
        : {}),
      // The key of no service: the page's test answers for it.
      ...(parts.has('gif')
        ? {
            gifKey: 'dev',
            chat: [
              ...linesOf(ROOM, seats, name).slice(0, 2),
              {
                line: 90,
                from: 1,
                by: personOf(1, name),
                text: '',
                gif: {
                  id: 'cat',
                  url: `${MEDIA[0]}dev/cat.gif`,
                  width: 300,
                  height: 200,
                  title: 'Surprised cat',
                },
              },
            ],
          }
        : {}),
      ...(parts.has('refused')
        ? { chatRefused: { reason: { TooManyLines: { wait_ms: 3000 } }, at: 1 } }
        : {}),
    })
    const others = Array.from({ length: seats - 1 }, (_, n) => personOf(n + 1, name))
    const timers = [
      setTimeout(() => {
        if (parts.has('say')) {
          others.forEach((person, n) => hear(store, person, SAID[n % SAID.length] ?? ''))
          hear(store, WATCHERS[0]!, 'What a turn, I did not see that coming.')
        }
        if (parts.has('call'))
          hear(store, personOf(1, name), `@${name(0)} do you respond?`, [personOf(0, name)])
        if (parts.has('burst') || parts.has('react')) {
          const about = store.getState().view?.stack.cards?.at(-1)
          const rounds = parts.has('burst') ? 12 : 2
          for (let round = 0; round < rounds; round += 1)
            [...others, ...WATCHERS].forEach((by, n) =>
              setTimeout(
                () =>
                  window.dispatchEvent(
                    new CustomEvent<TableReaction>('dev-reaction', {
                      detail: { emoji: ['😂', '😮', '👏', '🎉'][(n + round) % 4] ?? '😂', by, about },
                    }),
                  ),
                round * 120 + n * 30,
              ),
            )
        }
      }, 1200),
    ]
    return () => timers.forEach(clearTimeout)
  }, [session, talk])
}
