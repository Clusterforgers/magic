/** Moments of an evening for fresh readers: which pictures they see, what they are asked, and what was true there. */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { KINDS, NAMES } from './decks.mjs'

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

/** Who sits at the table of `game`. */
const namesOf = (game) => KINDS[game.kind](game.from).names ?? NAMES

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
  let told = []
  let question = null
  for (const line of lines) {
    if (line.what === 'events') {
      at = { active: line.active, step: line.step, stack: line.stack }
      events = [...events, ...line.events].slice(-12)
      told = [...told, ...(line.told ?? [])]
    } else if (line.what === 'asked') {
      at = { active: line.active, step: line.step, stack: line.stack }
      asked = line.kind
      question = line
    } else if (line.what === 'answered') {
      // The next question may arrive before the note of the answer to the last one.
      if (line.kind === asked && line.id === question?.id) asked = null
      const last = shown.at(-1)
      if (last !== undefined) last.did ??= line.said
    } else if (line.what === 'picture' && at.active !== null && !/stuck|end/.test(line.name)) {
      shown.push({
        game: game.id,
        size: game.size,
        file: path.join(place, 'pictures', line.name),
        turn: namesOf(game)[at.active],
        step: at.step,
        stack: at.stack,
        asked,
        events,
        told,
        question:
          asked === null
            ? undefined
            : { text: question.text, source: question.source, answers: question.answers },
      })
      told = []
    }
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

/**
 * `count` pictures of one game in their order, for a reader who follows it: `from` is the share of the game that is
 * over at the first. Pictures of the same bare pass one after another are left out, as a player lets them go by.
 */
export function walkOf(dir, game, count, from) {
  const all = pictures(path.join(dir, game.id), game)
  const worth = all.filter(
    (one, index) => one.told.length > 0 || one.asked !== all[index - 1]?.asked || one.did !== 'pass',
  )
  const start = Math.min(Math.floor(worth.length * from), Math.max(0, worth.length - count))
  return worth.slice(start, start + count)
}

const TABLES = {
  commander: 'It is a game of Commander: four players, each against all others.',
  duel: 'It is a game of two players.',
  giant: 'It is a game of Two-Headed Giant: Ana and Cy are a team against Bo and Di.',
  boss: 'It is a fight of friends against a boss: Ana and Bo play together against Vex, who has more life and special powers.',
}

export const walkBrief = (game) => {
  const names = KINDS[game.kind](game.from).names ?? NAMES
  return `You are looking at an app for the first time: a website where friends play the card game Magic: The Gathering.
You know the card game well. You have never seen this app and know nothing about how it works.
The player whose screen you see is called ${names[0]}. ${TABLES[game.kind]}
The pictures are of one game, in order; some seconds or some presses lie between two of them, and other players act in between. The art of the cards is missing on purpose: do not mention it.

Go through the pictures one after another. Look at each with the Read tool before you answer for it, and do not go back to change an answer. For each say, from the pictures alone,
1. "turn": the name of the player whose turn it is;
2. "happened": in one short sentence, what has happened in the game since the picture before (who did what, to what);
3. "can": in one short sentence, what ${names[0]} is asked or able to do now, or for whom or what the game waits;
4. "press": what you would press now to go on in a sensible way, in the words on it, or "nothing";
5. "expect": what you expect to happen after that press, in one short sentence;
6. "sure": from 1 (guessing) to 5 (certain);
7. "unsure": what on this screen you could not explain, looked for and did not find, or found misleading; "" if nothing.
Do not look at any other file. Do not guess kindly: say "cannot tell" where you cannot.
`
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
