//! Goal: the choices of the talk survive a reload, and whatever stands in the storage, reading it gives usable ones.
import { afterEach, describe, expect, it } from 'vitest'
import { chatLine, seatedPerson, watchingPerson } from '@/test-utils/chat'
import { lineOf } from './talk'
import { DEFAULT_TALK, heardLines, setMuted, setTalkPrefs, talkPrefs, TALK_PREFS_KEY } from './talkPrefs'
import type { TalkPrefs } from './talkPrefs'

afterEach(() => window.localStorage.removeItem(TALK_PREFS_KEY))

it.each<[string, string, TalkPrefs]>([
  ['nothing readable', '{', DEFAULT_TALK],
  ['another shape', '[1]', DEFAULT_TALK],
  ['null', 'null', DEFAULT_TALK],
  ['a part', '{"bubbles":false}', { ...DEFAULT_TALK, bubbles: false }],
  ['names that are none', '{"muted":["bo",3,null]}', { ...DEFAULT_TALK, muted: ['bo'] }],
])('reads %s', (_name, kept, prefs) => {
  window.localStorage.setItem(TALK_PREFS_KEY, kept)
  expect(talkPrefs()).toEqual(prefs)
})

it('keeps what was chosen and mutes a name once, in any case', () => {
  setTalkPrefs({ reactions: false })
  setMuted('Bo Peep', true)
  setMuted('BO PEEP', true)
  expect(JSON.parse(window.localStorage.getItem(TALK_PREFS_KEY) ?? '')).toEqual({
    ...DEFAULT_TALK,
    reactions: false,
    muted: ['bo peep'],
  })
  setMuted('bo peep', false)
  expect(talkPrefs().muted).toEqual([])
})

describe('the lines heard', () => {
  const lines = [
    lineOf(chatLine(0, 'mine', seatedPerson(0, 'Ada'))),
    lineOf(chatLine(1, 'bo', seatedPerson(1, 'Bo'))),
    lineOf(chatLine(2, 'mira', watchingPerson(0, 'Mira'))),
  ]
  it.each<[string, Partial<TalkPrefs>, string[]]>([
    ['all', {}, ['mine', 'bo', 'mira']],
    ['no spectators', { spectators: false }, ['mine', 'bo']],
    ['one muted', { muted: ['bo'] }, ['mine', 'mira']],
    ['somebody named like this seat', { muted: ['ada'] }, ['mine', 'bo', 'mira']],
  ])('%s', (_name, change, expected) => {
    const heard = heardLines({ ...DEFAULT_TALK, ...change }, lines, { seat: 0, watcher: null })
    expect(heard.map((line) => line.text)).toEqual(expected)
  })
})
