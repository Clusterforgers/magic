// Rebuilds docs/ROADMAP.md and docs/cards-backlog.md from the order in research/order.tsv.
//
//   node scripts/order-lists.mjs            writes both lists and says what it did
//   node scripts/order-lists.mjs --dry      says it and writes nothing
//   --table FILE, --prose FILE, --roadmap FILE, --backlog FILE name other files (the tests do)
//
// The table has one row per item:
//   id, list (roadmap or backlog), section, state, seen, round, pack, rank, size, drop, wording, and columns for readers.
// What happens to an open line `- [ ] (id) text`:
//   - the table does not know the id: it stands under "Not placed yet" of its own list, word for word;
//   - `seen` (the digest of the text the table judged) no longer fits: the live text stays and is named; a line the
//     table would drop stands under "Not placed yet";
//   - the row has a reason in `drop`: the line goes and is printed with the reason;
//   - otherwise it stands in its section by rank, with the table's wording where there is one. A claim `[~]` stays.
// A row whose id is in neither list is an item that another piece finished, unless its state is `new`: then it is added.
// The rounds of the table become the section "Next rounds" of the roadmap, and the text of research/order-prose.md the
// sections it names. A run on lists that are already in order changes nothing.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const UNPLACED = 'Not placed yet';
const ROUNDS = 'Next rounds';
const ITEM = /^- \[(.)\] \(([^)\s]+)\) (.*)$/;

/** The first eight hex digits of a text's digest, as the column `seen` holds them. */
export function digest(text) {
  return createHash('sha1').update(text.trim()).digest('hex').slice(0, 8);
}

/** The rows of a table with a header, as objects. */
export function readTable(source) {
  const [header, ...rows] = source.split('\n').filter((line) => line.trim() !== '');
  const names = header.split('\t');
  return rows.map((row, index) => {
    const cells = row.split('\t');
    if (cells.length !== names.length) throw new Error(`row ${index + 2} has ${cells.length} cells, not ${names.length}`);
    return Object.fromEntries(names.map((name, i) => [name, cells[i].trim()]));
  });
}

/** A document as its head and its sections: each with its prose lines and its items (an item keeps its indented lines). */
export function readDocument(source) {
  const sections = [{ title: '', prose: [], items: [] }];
  let item = null;
  for (const line of source.replace(/\n+$/, '').split('\n')) {
    const section = sections.at(-1);
    const found = ITEM.exec(line);
    if (line.startsWith('## ')) {
      sections.push({ title: line.slice(3).trim(), prose: [], items: [] });
      item = null;
    } else if (found) {
      item = { mark: found[1], id: found[2], text: found[3], more: [] };
      section.items.push(item);
    } else if (item && /^\s+\S/.test(line)) {
      item.more.push(line);
    } else {
      item = null;
      section.prose.push(line);
    }
  }
  return sections;
}

const itemLines = (item) => [`- [${item.mark}] (${item.id}) ${item.text}`, ...item.more];
const trimmed = (lines) => lines.join('\n').trim();

/** The section "Next rounds": a line per pack, the ids still open in the order of their rank. */
function roundLines(rows, open) {
  const packs = new Map();
  for (const row of rows) {
    if (!/^\d+$/.test(row.round) || !open.has(row.id)) continue;
    const key = `${row.round}\t${row.pack}`;
    packs.set(key, [...(packs.get(key) ?? []), row]);
  }
  const lines = [];
  let round = '';
  for (const [key, members] of [...packs].sort((a, b) => Number(a[0].split('\t')[0]) - Number(b[0].split('\t')[0]))) {
    const [number, pack] = key.split('\t');
    if (number !== round) lines.push(...(round ? [''] : []), number === '0' ? 'Under way' : `Round ${number}`, '');
    round = number;
    const hours = members.reduce((sum, row) => sum + (Number(row.size) || 0), 0);
    lines.push(`- ${pack}: ${members.map((row) => row.id).join(', ')}${hours ? `; about ${hours} h` : ''}`);
  }
  return lines;
}

/**
 * Both lists in the order of the table.
 * @param {{roadmap: string, backlog: string}} sources the lists as they are
 * @param {Record<string, string>[]} table the rows of research/order.tsv
 * @param {string} prose sections of the roadmap that replace those of the same title
 */
export function orderLists(sources, table, prose = '') {
  const rows = new Map();
  for (const row of table) {
    if (rows.has(row.id)) throw new Error(`the table names ${row.id} twice`);
    if (!row.drop && !(row.list in sources)) throw new Error(`${row.id} has no list`);
    rows.set(row.id, row);
  }
  const report = { dropped: [], changed: [], unplaced: [], added: [], finished: [], prose: [] };
  const documents = {};
  const placed = { roadmap: [], backlog: [] };
  const unplaced = { roadmap: [], backlog: [] };
  const met = new Set();
  for (const list of Object.keys(sources)) {
    documents[list] = readDocument(sources[list]);
    for (const item of documents[list].flatMap((section) => section.items)) {
      if (met.has(item.id)) throw new Error(`${item.id} stands in the lists twice`);
      met.add(item.id);
      const row = rows.get(item.id);
      const known = row && (digest(item.text) === row.seen || item.text === row.wording);
      if (!row || (row.drop && (!known || item.mark !== ' '))) {
        unplaced[list].push(item);
        report.unplaced.push(row ? `${item.id} (changed or claimed since the table wanted to drop it)` : item.id);
      } else if (row.drop) {
        report.dropped.push(`${item.id}: ${row.drop}`);
      } else {
        if (!known) report.changed.push(item.id);
        placed[row.list].push({ ...item, text: known && row.wording ? row.wording : item.text, row });
      }
    }
  }
  for (const row of rows.values()) {
    if (met.has(row.id) || row.drop) continue;
    if (row.state === 'new') {
      placed[row.list].push({ mark: ' ', id: row.id, text: row.wording, more: [], row });
      report.added.push(row.id);
    } else report.finished.push(row.id);
  }
  const open = new Set([...placed.roadmap, ...placed.backlog].map((item) => item.id));
  const written = readDocument(prose).filter((section) => section.title);
  const texts = {};
  for (const list of Object.keys(sources)) {
    const items = placed[list].sort((a, b) => Number(a.row.rank) - Number(b.row.rank));
    const titles = [...new Set(items.map((item) => item.row.section))];
    const kept = documents[list].filter((section) => section.items.length === 0 && ![UNPLACED, ROUNDS].includes(section.title));
    const intro = new Map();
    for (const section of documents[list]) {
      if (section.items.length === 0 || !trimmed(section.prose)) continue;
      if (titles.includes(section.title) || section.title === UNPLACED) intro.set(section.title, trimmed(section.prose));
      else report.prose.push(`${section.title}: ${trimmed(section.prose)}`);
    }
    const blocks = [];
    const add = (title, ...parts) => blocks.push([...(title ? [`## ${title}`] : []), ...parts.filter(Boolean)].join('\n\n'));
    const replaced = new Map(list === 'roadmap' ? written.map((section) => [section.title, trimmed(section.prose)]) : []);
    for (const section of kept) {
      if (titles.includes(section.title)) continue;
      add(section.title, replaced.get(section.title) ?? trimmed(section.prose));
      replaced.delete(section.title);
    }
    for (const [title, text] of replaced) add(title, text);
    const rounds = list === 'roadmap' ? roundLines(table.filter((row) => !row.drop).sort((a, b) => Number(a.rank) - Number(b.rank)), open) : [];
    if (rounds.length) add(ROUNDS, rounds.join('\n'));
    for (const title of titles) {
      const lines = items.filter((item) => item.row.section === title).flatMap(itemLines);
      add(title, intro.get(title), lines.join('\n'));
    }
    if (unplaced[list].length) add(UNPLACED, intro.get(UNPLACED), unplaced[list].flatMap(itemLines).join('\n'));
    texts[list] = `${blocks.join('\n\n')}\n`;
  }
  return { texts, report };
}

function main(argv) {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const files = { table: 'research/order.tsv', prose: 'research/order-prose.md', roadmap: 'docs/ROADMAP.md', backlog: 'docs/cards-backlog.md' };
  for (const name of Object.keys(files)) {
    const at = argv.indexOf(`--${name}`);
    files[name] = at < 0 ? path.join(root, files[name]) : path.resolve(argv[at + 1]);
  }
  const read = (name) => readFileSync(files[name], 'utf8');
  const { texts, report } = orderLists({ roadmap: read('roadmap'), backlog: read('backlog') }, readTable(read('table')), read('prose'));
  for (const [kind, lines] of Object.entries(report)) {
    console.log(`${kind}: ${lines.length}`);
    for (const line of lines) console.log(`  ${line}`);
  }
  if (argv.includes('--dry')) return;
  for (const [list, text] of Object.entries(texts)) writeFileSync(files[list], text);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
