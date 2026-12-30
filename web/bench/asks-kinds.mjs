/**
 * How many questions of real cards say too little, kind by kind (docs/ui-measure.md, What a question says).
 *
 *   node web/bench/asks-kinds.mjs words.jsonl [--list kind] [--json]
 *
 * Reads what `asks.mjs` wrote. A kind counts the questions of it and the cards that ask one.
 */
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'

const { values: options, positionals } = parseArgs({
  allowPositionals: true,
  options: { list: { type: 'string' }, json: { type: 'boolean', default: false } },
})

const NOUNS =
  'card|creature|permanent|spell|token|land|artifact|enchantment|aura|equipment|vehicle|planeswalker|ability'
const GOES_BACK = new RegExp(
  `\\b(it|its|them|they|(?:that|this) (?:${NOUNS}|player|opponent)|(?:those|these) (?:${NOUNS})s|the (?:exiled|revealed|chosen) cards?|the creature that entered)\\b`,
  'iu',
)
/** What is counted is nothing an "it" goes back to. */
const COUNTED =
  /\b(?:a|an|\d+|one|two|three|any number of|another)\s+(?:additional\s+)?(?:\S+\s+)?(?:counters?|life|damage|copy|energy)\b/giu
const SAYS_A_THING =
  /\b(?:a|an|another|target|targets|one|two|three|four|five|each|all|any|top|up to|other|\d+)\b/iu

/** Whether a word goes back to something the question has not named. `words` is the question without its asker. */
function namesNothing(words) {
  const plain = words.replaceAll(/"[^"]*"/gu, '""')
  if (plain.trim() === '' || /^do you want to do this\?$/iu.test(plain)) return true
  if (/^(shuffle|repeat this process|copy)\?$/iu.test(plain)) return true
  const found = GOES_BACK.exec(plain)
  if (found === null) return false
  const before = plain.slice(0, found.index).replaceAll(COUNTED, ' ')
  // A name before the word is what it goes back to.
  const named = /(?<=\S\s+(?:\S+\s+)*)[A-Z][\w'-]+/u.test(before)
  return !named && !SAYS_A_THING.test(before)
}

/** Whether a number is spoken of and not given. */
function numberMissing({ words, kind }) {
  const plain = words.replaceAll(/"[^"]*"/gu, '""').replaceAll(/\{[^}]*\}/gu, '')
  if (/\bthat (many|much)\b/iu.test(plain)) return true
  if (kind === 'ChooseNumber') return false
  return /(?<![\w'])X(?![\w'])/u.test(plain) && !/\(\d+ now\)/u.test(plain)
}

const RULES_WORDS = [
  /\ba value for X\b/iu,
  /\(time \d+ this turn\)/iu,
  /\b(?:untapped|nonland|noncreature|black|green|red|white|blue) other\b/iu,
  /\bin a (?:library|hand|graveyard)\b/iu,
  /\bor \w+(?: \w+)? or\b/iu,
  /\b1 (?:\+1\/\+1 counters?|cards|1\/1)\b/iu,
  /\bmay (?:you may|choose a new target)\b/iu,
  /\byou own to put\b/iu,
  /^(?:[IVX]+|\+ \{\d+\}|[A-Z][\w ]{2,20}) — /u,
  /^(?:You may|and |instead|If )/u,
  /\bHave \S.* until end of turn\?$/u,
  /(?:,|\sthe number of \w+)\.$/u,
  /^\S.*\b(?:dies|enters|deals combat damage to a player), /u,
]

/** A choice that says how many of what, and not what for. */
function noPurpose({ words, kind }) {
  if (kind !== 'ChooseCards' && kind !== 'ChooseOption') return false
  const plain = words.trim()
  if (!/^choose (?:a|an|one|two|another|up to|any number|\d+)\b/iu.test(plain)) return false
  return !/(?:\sto\s(?!\d|one|two|three|x\b)|\bfor\b|\bas\b|;|:| color| type| name| player| opponent)/iu.test(
    plain,
  )
}

/** A button that does not say what a press does: "Confirm" for nothing, a number, a bare Yes. */
function silentButton({ buttons, kind }) {
  if (buttons.includes('Yes') || buttons.includes('No')) return true
  if (buttons.some((label) => /^Choose \d+$/u.test(label))) return true
  // A Confirm that may be pressed before anything is chosen.
  return (
    ['ChooseCards', 'ChooseTargets', 'ChooseCosts', 'ChooseMode'].includes(kind) &&
    buttons.some((label) => /^Confirm\b/u.test(label))
  )
}

const KINDS = {
  'names nothing': ({ words }) => namesNothing(words),
  'a number that is not there': numberMissing,
  'rules language or broken words': ({ words }) => RULES_WORDS.some((rule) => rule.test(words)),
  'not what the choice is for': noPurpose,
  'a button that does not say what happens': silentButton,
  'cut on a phone': ({ size, cut }) => size === '390x844' && cut,
  'its clause cut on a phone': ({ size, quoteCut }) => size === '390x844' && quoteCut,
}

const rows = readFileSync(positionals[0], 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => JSON.parse(line))
  .filter((row) => row.question !== undefined)
  .map((row) => ({ clause: '', ...row, words: row.question }))

const report = {}
for (const [name, is] of Object.entries(KINDS)) {
  const phone = name.endsWith('on a phone')
  const found = rows.filter((row) => (phone || row.size !== '390x844') && is(row))
  report[name] = { questions: found.length, cards: new Set(found.map((row) => row.card)).size }
  if (options.list === name) {
    const seen = new Map()
    for (const row of found) {
      const said = `${row.kind} | ${row.words} | ${row.buttons.join(' / ')}`
      seen.set(said, [...(seen.get(said) ?? []), row.card])
    }
    for (const [said, cards] of [...seen].sort((a, b) => b[1].length - a[1].length)) {
      console.log(`${cards.length} | ${said} | ${cards[0]}`)
    }
  }
}
const wide = rows.filter((row) => row.size !== '390x844')
// The same words over different clauses: a player cannot tell one question from the other.
const clauses = new Map()
for (const { words, clause, kind } of wide) {
  if (clause === '') continue
  const key = `${kind} ${words}`
  clauses.set(key, new Set([...(clauses.get(key) ?? []), clause.toLowerCase()]))
}
const reads = ({ words, kind, clause }) =>
  clause !== '' &&
  !['ChooseTargets', 'OrderTriggers'].includes(kind) &&
  noPurpose({ words, kind }) &&
  clauses.get(`${kind} ${words}`).size > 1
const same = wide.filter(reads)
report['reads the same as another question'] = {
  questions: same.length,
  cards: new Set(same.map((row) => row.card)).size,
}
if (options.json) console.log(JSON.stringify(report, null, 1))
else {
  console.log(`${wide.length} questions of ${new Set(wide.map((row) => row.card)).size} cards`)
  for (const [name, { questions, cards }] of Object.entries(report)) {
    console.log(`${String(questions).padStart(5)} questions ${String(cards).padStart(5)} cards  ${name}`)
  }
}
