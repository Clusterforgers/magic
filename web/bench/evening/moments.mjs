/** Moments of an evening for fresh readers: which pictures they see, what they are asked, and what was true there. */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { NAMES } from './decks.mjs'

/** How many pictures a reader sees. */
const PACKET = 20

/** The same numbers for the same seed, from 0 to 1. */
function dice(seed) {
  let state = seed >>> 0
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    return state / 2 ** 32
  }
}

/** Every picture of the game in `place` with whose turn it was, what was asked there and the events just before. */
function pictures(place, game) {
  const lines = readFileSync(path.join(place, 'record.jsonl'), 'utf8')
    .split('\n')
    .filter(Boolean)
    .map(JSON.parse)
  const shown = []
  let at = { active: null, step: null, stack: 0 }
  let asked = null
  let events = []
  for (const line of lines) {
    if (line.what === 'events') {
      at = { active: line.active, step: line.step, stack: line.stack }
      events = [...events, ...line.events].slice(-12)
    } else if (line.what === 'asked') {
      at = { active: line.active, step: line.step, stack: line.stack }
      asked = line.kind
    } else if (line.what === 'answered') asked = null
    else if (line.what === 'picture' && at.active !== null && !/stuck|end/.test(line.name))
      shown.push({
        game: game.id,
        size: game.size,
        file: path.join(place, 'pictures', line.name),
        turn: NAMES[at.active],
        step: at.step,
        stack: at.stack,
        asked,
        events,
      })
  }
  return shown
}

/**
 * `count` moments of the games in `dir`, spread over what is asked, whose turn it is and the sizes: the kinds take
 * turns, so a question asked once is as likely to be seen as one asked a hundred times.
 */
export function momentsOf(dir, games, count, seed) {
  const roll = dice(seed)
  const kinds = new Map()
  for (const one of games.flatMap((game) => pictures(path.join(dir, game.id), game))) {
    const kind = `${one.asked ?? 'waiting'} ${one.turn === NAMES[0]} ${one.stack > 0} ${one.size === 390}`
    kinds.set(kind, [...(kinds.get(kind) ?? []), one])
  }
  const piles = [...kinds.values()]
    .map((pile) => ({ pile, order: roll() }))
    .toSorted((a, b) => a.order - b.order)
  const chosen = []
  while (chosen.length < count && piles.some(({ pile }) => pile.length > 0))
    for (const { pile } of piles) {
      if (chosen.length === count || pile.length === 0) continue
      chosen.push(...pile.splice(Math.floor(roll() * pile.length), 1))
    }
  return chosen
}

/** Which moments each of `readers` sees: every moment as often as any other, each reader another order. */
export function deal(count, readers, seed) {
  const roll = dice(seed + 1)
  const hands = Array.from({ length: readers }, () => [])
  for (let slot = 0; slot < readers * Math.min(PACKET, count); slot += 1)
    hands[slot % readers].push(slot % count)
  return hands.map((hand) =>
    [...new Set(hand)]
      .map((moment) => ({ moment, order: roll() }))
      .toSorted((a, b) => a.order - b.order)
      .map((one) => one.moment),
  )
}

export const BRIEF = `You are looking at an app for the first time: a website where friends play the card game Magic: The Gathering.
You know the card game. You have never seen this app and know nothing about how it works.
The player whose screen you see is called ${NAMES[0]}; the other three are ${NAMES.slice(1).join(', ')}.

For each picture listed below: look at the picture (use the Read tool on its path) and say, from the picture alone,
1. "turn": the name of the player whose turn it is;
2. "happened": in one short sentence, what has just happened in the game;
3. "asked": in one short sentence, what the screen asks ${NAMES[0]} to do now, or "nothing" and whom or what the game waits for;
4. "press": what you would press now if you wanted to go on, in the words on it, or "nothing" if there is nothing to press; and "x" and "y", its place in pixels of the picture (null for nothing);
5. "unsure": what on this screen you could not explain, in a few words, or "".
Do not look at any other file. Answer as somebody who sees it for the first time, and do not guess kindly: say "cannot tell" where you cannot.
`
