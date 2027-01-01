// Turns a table of known combos into the small one the bots read (crates/mtg-testkit/data/combos.tsv).
//
//   node scripts/combos.mjs <combos.tsv> [--cards <cards.jsonl>] [--out <file>]
//
// <combos.tsv> has a combo a line, split by tabs: popularity, mana, `Card@ZONES + Card@ZONES`, results split by `; `, id,
// and 1 when it needs something more. <cards.jsonl> has a Scryfall card a line, for cards the corpus does not hold.
// A combo stays when Commander allows each of its cards and the engine plays each automatically (no row in
// crates/mtg-cli/tests/fixtures/not_automatic.tsv). The table it writes is told in its own head.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const CORPUS = path.join(ROOT, 'crates/mtg-cards/tests/fixtures/corpus');
const UNPLAYED = path.join(ROOT, 'crates/mtg-cli/tests/fixtures/not_automatic.tsv');
const TABLE = path.join(ROOT, 'crates/mtg-testkit/data/combos.tsv');

const WINS = [
  /^(near-)?infinite (combat )?damage/i,
  /^(near-)?infinite lifeloss/i,
  /^(near-)?infinite mill/i,
  /^(near-)?infinite turns/i,
  /^(near-)?infinite combat phases/i,
  /^(near-)?infinite poison/i,
  /^(near-)?infinite creature tokens with haste/i,
  /^win the game/i,
  /(opponent|opponents|player|total) loses? the game/i,
];
const ENDLESS = [
  /^(near-)?infinite .*\bmana\b/i,
  /^(near-)?infinite (card draw|draw triggers)/i,
  /^(near-)?infinite .*\btokens\b/i,
  /^(near-)?infinite lifegain$/i,
  /^infinitely (large|powerful)/i,
];

/** What a combo's results do to a game: W wins or kills at once, E is endless mana, draw, tokens or life, V mere value. */
export function kind(results) {
  const any = (tests) => results.some((result) => tests.some((test) => test.test(result)));
  if (any(WINS)) return 'W';
  return any(ENDLESS) ? 'E' : 'V';
}

/** The mana value of a cost such as `{2}{U/R}{B}`; words and X count nothing. */
export function manaValue(cost) {
  let sum = 0;
  for (const [, symbol] of cost.matchAll(/\{([^}]*)\}/g)) {
    if (/^\d+$/.test(symbol)) sum += Number(symbol);
    else if (symbol !== 'X') sum += 1;
  }
  return sum;
}

/** The cards of `Card@ZONES + Card@ZONES`. */
export function pieces(text) {
  return text.split(' + ').map((piece) => {
    const at = piece.lastIndexOf('@');
    return { name: piece.slice(0, at), zones: piece.slice(at + 1) };
  });
}

/** What a Scryfall card says of itself; none for one Commander does not allow (a trimmed record says nothing of that). */
export function read(card) {
  const legal = card.legal ?? card.legalities?.commander ?? 'legal';
  if (legal !== 'legal' || !card.name || card.object === 'error') return null;
  return { identity: (card.color_identity ?? []).join(''), cost: Math.round(card.cmc ?? 0) };
}

/** The table of `rows` whose cards `cards` knows and `unplayed` does not name, with how many of each size stayed. */
export function table(rows, cards, unplayed) {
  const counts = { 2: 0, 3: 0, W: 0, E: 0, V: 0, dropped: 0 };
  const kept = [];
  const used = new Set();
  for (const row of rows) {
    const [popularity, mana, held, results, , more] = row.split('\t');
    const parts = pieces(held);
    if (parts.some(({ name }) => !cards.get(name) || unplayed.has(name))) {
      counts.dropped += 1;
      continue;
    }
    const does = kind(results.split('; '));
    counts[parts.length] += 1;
    counts[does] += 1;
    for (const { name } of parts) used.add(name);
    kept.push({ popularity, mana: manaValue(mana), does, more: more.trim() === '1', parts });
  }
  const names = [...used].sort((a, b) => (a < b ? -1 : 1));
  const index = new Map(names.map((name, at) => [name, at]));
  const lines = names.map((name) => {
    const { identity, cost } = cards.get(name);
    return `${name}\t${identity || '-'}\t${cost}`;
  });
  lines.push('');
  for (const { popularity, mana, does, more, parts } of kept) {
    const held = parts.map(({ name, zones }) => `${index.get(name)}${zones}`).join(' ');
    lines.push(`${popularity}\t${mana}\t${does}${more ? '+' : ''}\t${held}`);
  }
  return { lines, counts };
}

const HEAD = [
  '# Known combos of two and three cards, from Commander Spellbook (commanderspellbook.com); written by scripts/combos.mjs.',
  '# The cards, a line each: name, colour identity (- for none), mana value. After an empty line the combos: how many decks',
  '# hold it, the mana it takes, what it does (W wins or kills, E endless mana, draw, tokens or life, V mere value; + needs',
  '# something more) and its cards by their line from 0, each with the zones it may be in (B battlefield, H hand,',
  '# G graveyard, E exile, L library, C command zone; ! as the commander alone).',
];

/** Runs the program with the arguments `args`. */
function main(args) {
  const option = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  const lines = (file) =>
    readFileSync(file, 'utf8')
      .split('\n')
      .filter((line) => line && !line.startsWith('#'));
  const cards = new Map();
  const add = (card) => {
    const front = card.card_faces?.[0]?.name;
    for (const name of [card.name, front, card.asked]) {
      if (name && !cards.get(name)) cards.set(name, read(card));
    }
  };
  for (const file of readdirSync(CORPUS)) add(JSON.parse(readFileSync(path.join(CORPUS, file), 'utf8')));
  if (option('--cards')) for (const line of lines(option('--cards'))) add(JSON.parse(line));
  const unplayed = new Set(lines(UNPLAYED).map((line) => line.split('\t')[0]));
  const made = table(lines(args[0]), cards, unplayed);
  writeFileSync(option('--out') ?? TABLE, `${[...HEAD, ...made.lines].join('\n')}\n`);
  console.log(JSON.stringify(made.counts));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
