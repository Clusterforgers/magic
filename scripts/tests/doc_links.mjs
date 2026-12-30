// Goal: a dead pointer of each kind is named and a live one is not, and the repository has none.
import { spawnSync } from 'node:child_process';
import { anchor, deadPointers, targets } from '../doc-links.mjs';

let failures = 0;
const engine = targets('# Engine\n\n## Mana costs\n\n### By-hand lines\n\n- **Seed**: a number.\n\n| House rule | Value |\n|---|---|\n');
const read = (file, only) => (only ? (file === 'scripts/check.sh' ? {} : null) : file === 'docs/engine.md' ? engine : null);
const cases = [
  ['a link', 'docs/a.md', '[engine.md](engine.md)', 0],
  ['a link to nowhere', 'docs/a.md', '[x](gone.md)', 1],
  ['an anchor', 'docs/a.md', '[x](engine.md#by-hand-lines)', 0],
  ['a dead anchor', 'docs/a.md', '[x](engine.md#lines)', 1],
  ['a heading in words', 'docs/a.md', '([engine.md](engine.md), Mana costs)', 0],
  ['a dead heading in words', 'docs/a.md', '([engine.md](engine.md), Payment)', 1],
  ['words that name no heading', 'docs/a.md', '[engine.md](engine.md), which holds the rest', 0],
  ['a link out of the web', 'docs/a.md', '[x](https://example.org/gone.md)', 0],
  ['a file beside the docs', 'docs/a.md', '[x](../scripts/check.sh)', 0],
  ['a comment', 'src/a.rs', '//! See `docs/engine.md`, Mana costs.', 0],
  ['a bold term', 'src/a.rs', '// docs/engine.md, "Seed"', 0],
  ['a table cell', 'src/a.rs', '// (docs/engine.md, House rule)', 0],
  ['a comment to nowhere', 'src/a.rs', '// (docs/gone.md)', 1],
  ['a comment to a dead heading', 'src/a.rs', '// (docs/engine.md, Payment)', 1],
];
for (const [name, file, text, want] of cases) {
  const got = deadPointers(file, text, read);
  if (got.length === want) continue;
  failures += 1;
  console.log(`FAIL ${name}: ${JSON.stringify(got)}, want ${want}`);
}
for (const [heading, want] of [['Mana costs', 'mana-costs'], ['`Caps` and gates', 'caps-and-gates'], ["The player's pod", 'the-players-pod']]) {
  if (anchor(heading) === want) continue;
  failures += 1;
  console.log(`FAIL anchor of ${heading}: ${anchor(heading)}`);
}
const live = spawnSync('node', ['scripts/doc-links.mjs'], { encoding: 'utf8' });
if (live.status !== 0) {
  failures += 1;
  console.log(live.stdout.trim());
}
console.log(failures ? `doc-links: ${failures} cases failed` : `doc-links: ${cases.length + 4} cases ok`);
process.exit(failures ? 1 : 0);
