// Goal: every open line of both lists is placed, set aside or dropped with a reason, for made lists, for lists drawn at
// random and for the lists of the repository with its table; a second run changes nothing.
import { readFileSync } from 'node:fs';
import { digest, orderLists, readDocument, readTable } from '../order-lists.mjs';

let cases = 0;
let failures = 0;
const check = (name, got, want) => {
  cases += 1;
  if (JSON.stringify(got) === JSON.stringify(want)) return;
  failures += 1;
  console.log(`FAIL ${name}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
};
const COLUMNS = ['id', 'list', 'section', 'state', 'seen', 'round', 'pack', 'rank', 'size', 'drop', 'wording'];
const row = (id, cells) => ({ ...Object.fromEntries(COLUMNS.map((name) => [name, ''])), id, list: 'roadmap', section: 'Cards', state: 'open', rank: '1', ...cells });
const itemsOf = (text) => readDocument(text).flatMap((section) => section.items.map((item) => ({ ...item, section: section.title })));
const ids = (text) => itemsOf(text).map((item) => `${item.section}/${item.id}`);
const line = (id, text, mark = ' ') => `- [${mark}] (${id}) ${text}`;

const roadmap = `# Roadmap\n\nHead.\n\n## Status\n\n- Live\n\n## Old\n\nIntro.\n\n${line('a', 'first')}\n${line('b', 'second')}\n  more of b\n${line('c', 'third', '~')}\n`;
const backlog = `# Backlog\n\n## Words\n\n${line('d', 'fourth')}\n${line('e', 'fifth')}\n`;
const sources = { roadmap, backlog };

{
  const table = [
    row('a', { rank: '2', seen: digest('first'), wording: 'first, said better', round: '1', pack: 'one', size: '2' }),
    row('b', { rank: '1', seen: digest('second'), round: '1', pack: 'one', size: '2' }),
    row('c', { seen: digest('third'), drop: 'done' }),
    row('d', { seen: digest('fourth'), drop: 'a double of a' }),
    row('n', { state: 'new', wording: 'a new one', rank: '3', list: 'backlog', section: 'Words' }),
    row('z', { seen: digest('gone') }),
  ];
  const { texts, report } = orderLists(sources, table, '## Status\n\n- Newer\n');
  check('items stand by rank, a claimed one is not dropped', ids(texts.roadmap), ['Cards/b', 'Cards/a', 'Not placed yet/c']);
  check('an unknown one is set aside, a new one added', ids(texts.backlog), ['Words/n', 'Not placed yet/e']);
  check('a better wording is taken', itemsOf(texts.roadmap)[1].text, 'first, said better');
  check('the lines under an item go with it', itemsOf(texts.roadmap)[0].more, ['  more of b']);
  check('a claim stays', itemsOf(texts.roadmap)[2].mark, '~');
  check('a dropped line is named', report.dropped, ['d: a double of a']);
  check('a finished one is named', report.finished, ['z']);
  check('prose of a section that goes is named', report.prose, ['Old: Intro.']);
  check('the rounds name their packs', texts.roadmap.includes('## Next rounds\n\nRound 1\n\n- one: b, a; about 4 h\n'), true);
  check('the status is the new one', texts.roadmap.includes('- Newer') && !texts.roadmap.includes('- Live'), true);
  check('a second run changes nothing', orderLists(texts, table, '## Status\n\n- Newer\n').texts, texts);
}
for (const [name, cells, where, text] of [
  ['a line changed since keeps its words', { wording: 'other' }, 'Cards/a', 'first'],
  ['a line changed since is not dropped', { drop: 'done' }, 'Not placed yet/a', 'first'],
]) {
  const { texts } = orderLists(sources, [row('a', { seen: '00000000', ...cells })]);
  check(name, itemsOf(texts.roadmap).filter((item) => item.id === 'a').map((item) => [`${item.section}/${item.id}`, item.text]), [[where, text]]);
}
for (const [name, table] of [
  ['an id twice in the table', [row('a', {}), row('a', {})]],
  ['a row without a list', [row('a', { list: '' })]],
]) {
  let refused = false;
  try {
    orderLists(sources, table);
  } catch {
    refused = true;
  }
  check(name, refused, true);
}

// Lists drawn at random: what goes in comes out, but for the lines with a reason.
let seed = 7;
const draw = (n) => (seed = (seed * 48271) % 2147483647) % n;
for (let round = 0; round < 200; round += 1) {
  const all = Array.from({ length: draw(30) }, (_, i) => ({ id: `i${i}`, text: `text ${draw(1000)}`, list: draw(2) ? 'roadmap' : 'backlog', mark: draw(9) ? ' ' : '~' }));
  const lists = Object.fromEntries(['roadmap', 'backlog'].map((list) => [list, `# ${list}\n\n${all.filter((item) => item.list === list).map((item) => `## S${draw(4)}\n\n${line(item.id, item.text, item.mark)}`).join('\n\n')}\n`]));
  const table = all.filter(() => draw(4)).map((item) => row(item.id, { list: draw(2) ? 'roadmap' : 'backlog', section: `T${draw(3)}`, rank: String(draw(50)), seen: draw(5) ? digest(item.text) : 'ffffffff', drop: draw(4) ? '' : 'why' }));
  const { texts, report } = orderLists(lists, table);
  const out = [...itemsOf(texts.roadmap), ...itemsOf(texts.backlog)].map((item) => `${item.id} ${item.text} ${item.mark}`);
  const gone = report.dropped.map((entry) => entry.split(':')[0]);
  check(`random lists ${round}`, [...out].sort(), all.filter((item) => !gone.includes(item.id)).map((item) => `${item.id} ${item.text} ${item.mark}`).sort());
  check(`random lists ${round}, again`, orderLists(texts, table).texts, texts);
}

// The repository's own table and lists.
const live = { roadmap: readFileSync('docs/ROADMAP.md', 'utf8'), backlog: readFileSync('docs/cards-backlog.md', 'utf8') };
const table = readTable(readFileSync('research/order.tsv', 'utf8'));
const prose = readFileSync('research/order-prose.md', 'utf8');
const { texts, report } = orderLists(live, table, prose);
const before = [...itemsOf(live.roadmap), ...itemsOf(live.backlog)].map((item) => item.id);
const after = [...itemsOf(texts.roadmap), ...itemsOf(texts.backlog)].map((item) => item.id);
const dropped = report.dropped.map((entry) => entry.split(':')[0]);
check('every open line of the repository is placed or named', before.filter((id) => !after.includes(id) && !dropped.includes(id)), []);
check('no line stands twice', after.length, new Set(after).size);
check('the repository twice', orderLists(texts, table, prose).texts, texts);

console.log(failures ? `order-lists: ${failures} of ${cases} cases failed` : `order-lists: ${cases} cases ok`);
process.exit(failures ? 1 : 0);
