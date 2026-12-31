// Goal: the table of combos the bots read keeps every combo whose cards may and do play and no other, sorts the results by
// what they do to a game, and the table of the repository names only cards it holds.
import { readFileSync } from 'node:fs';
import { kind, manaValue, pieces, read, table } from '../combos.mjs';

let cases = 0;
let failures = 0;
const check = (name, got, want) => {
  cases += 1;
  if (JSON.stringify(got) === JSON.stringify(want)) return;
  failures += 1;
  console.log(`FAIL ${name}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
};

for (const [results, want] of [
  [['Infinite lifegain', 'Infinite lifeloss'], 'W'],
  [['Exile your library', 'Win the game'], 'W'],
  [['Each opponent loses the game'], 'W'],
  [['Target opponent loses the game at the beginning of their next upkeep'], 'W'],
  [['Near-infinite damage'], 'W'],
  [['Infinite creature tokens with haste'], 'W'],
  [['Infinite self-mill'], 'V'],
  [['Infinite creature tokens'], 'E'],
  [['Infinite mana creatures you control can produce'], 'E'],
  [['Infinite colorless mana'], 'E'],
  [['Near-infinite card draw'], 'E'],
  [['Infinite lifegain'], 'E'],
  [['Infinite lifegain triggers'], 'V'],
  [['Infinite creature ETB', 'Infinite death triggers'], 'V'],
  [['Lock'], 'V'],
]) {
  check(results.join(), kind(results), want);
}
for (const [cost, want] of [
  ['', 0],
  ['{1}{U}{U}{B}', 4],
  ['{10}{X}{G/U}{B/P}', 12],
  ['{0} plus commander tax', 0],
]) {
  check(`cost ${cost}`, manaValue(cost), want);
}
check('pieces', pieces('A@B + B @ C@HB!'), [
  { name: 'A', zones: 'B' },
  { name: 'B @ C', zones: 'HB!' },
]);

check('allowed', read({ name: 'A', cmc: 2, color_identity: ['W'], legalities: { commander: 'legal' } }), { identity: 'W', cost: 2 });
check('trimmed', read({ name: 'A', cmc: 2 }), { identity: '', cost: 2 });
check('banned', read({ name: 'A', legalities: { commander: 'banned' } }), null);
check('no card', read({ object: 'error', status: 429 }), null);

const cards = new Map([
  ['Bond', { identity: 'B', cost: 5 }],
  ['Altar', { identity: '', cost: 3 }],
  ['Blood', { identity: 'B', cost: 5 }],
  ['Banned', null],
]);
const rows = [
  '900\t\tBond@B + Blood@B\tInfinite lifeloss\t1\t1',
  '800\t{2}\tBond@B + Altar@B + Blood@HB\tInfinite mana\t2\t0',
  '700\t\tBond@B + Banned@B\tInfinite lifeloss\t3\t0',
  '600\t\tBond@B + Unknown@B\tInfinite lifeloss\t4\t0',
];
const made = table(rows, cards, new Set());
check('counts', made.counts, { 2: 1, 3: 1, W: 1, E: 1, V: 0, dropped: 2 });
check('lines', made.lines, ['Altar\t-\t3', 'Blood\tB\t5', 'Bond\tB\t5', '', '900\t0\tW+\t2B 1B', '800\t2\tE\t2B 0B 1HB']);
check('unplayed', table(rows, cards, new Set(['Blood'])).counts.dropped, 4);

const held = readFileSync(new URL('../../crates/mtg-testkit/data/combos.tsv', import.meta.url), 'utf8');
const [names, combos] = held.split('\n\n').map((part) => part.trim().split('\n').filter((line) => !line.startsWith('#')));
const known = (line) => line.split('\t')[3].split(' ').every((piece) => Number.parseInt(piece, 10) < names.length);
check('every combo names cards of the table', combos.filter((line) => !known(line)), []);
check('it holds thousands of combos', combos.length > 10_000, true);

console.log(failures ? `${failures} of ${cases} cases failed` : `${cases} cases passed`);
process.exit(failures ? 1 : 0);
