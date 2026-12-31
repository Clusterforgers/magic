// Checks that what points into docs/ leads somewhere.
//
//   node scripts/doc-links.mjs [ROOT]    names each dead pointer as file:line and ends with 1 if there is one
//
// Looks at every tracked file for three kinds of pointer:
//   - a markdown link to a file or a heading: [text](engine.md), [text](engine.md#payment), [text](#payment);
//   - a file named in the text: docs/engine.md;
//   - a heading named after either: "docs/engine.md, Payment", "([engine.md](engine.md), Payment)". Only words that
//     start with a capital count as a heading, and a bold term or the first cell of a table row counts as one too.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** A heading as the anchor GitHub gives it. */
export function anchor(heading) {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[`*]/g, '')
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-');
}

const plain = (text) => text.replace(/[`*"\\]/g, '').trim().toLowerCase();

/** The anchors of a document and the names a pointer in words may use. */
export function targets(source) {
  const headings = [...source.matchAll(/^#+ +(.+)$/gm)].map((found) => found[1]);
  const bold = [...source.matchAll(/\*\*([^*\n]+?)[.:]?\*\*/g)].map((found) => found[1]);
  const cells = [...source.matchAll(/^\| *([^|\n]+?) *\|/gm)].map((found) => found[1]);
  const bullets = [...source.matchAll(/^\s*- ([^:.(\n]+?) *[:.(]/gm)].map((found) => found[1]);
  return { anchors: new Set(headings.map(anchor)), names: [...headings, ...bold, ...cells, ...bullets].map(plain).filter(Boolean) };
}

const LINK = /\]\((?!https?:|mailto:)([^)\s#]*)(?:#([^)\s]+))?\)/g;
const NAMED = /docs\/([\w-]+\.md)/g;
const WORDS = /^\)?,? ?\\?["'\u201c]?([A-Z][^.;:()\n"\\\u201d]*)/;

/** The dead pointers of one text; `read` gives a document's targets by its path, or null. */
export function deadPointers(file, source, read) {
  const dead = [];
  source.split('\n').forEach((line, index) => {
    const words = (doc, rest) => {
      const comma = /^\)?\]?, /.test(rest);
      const found = comma && WORDS.exec(rest.replace(/^\)?\]?, /, ''));
      if (!found) return;
      const named = plain(found[1]);
      const known = read(doc);
      if (known && !known.names.some((name) => named.startsWith(name) || name.startsWith(named))) {
        dead.push(`${file}:${index + 1}: ${doc} has no "${found[1].trim()}"`);
      }
    };
    if (file.endsWith('.md')) {
      for (const found of line.matchAll(LINK)) {
        const target = found[1] ? path.posix.normalize(path.posix.join(path.posix.dirname(file), found[1])) : file;
        const known = target.endsWith('.md') ? read(target) : read(target, true);
        if (!known) dead.push(`${file}:${index + 1}: no ${target}`);
        else if (found[2] && !known.anchors?.has(found[2])) dead.push(`${file}:${index + 1}: ${target} has no #${found[2]}`);
        else if (target.endsWith('.md') && !found[2]) words(target, line.slice(found.index + found[0].length));
      }
    }
    for (const found of line.matchAll(NAMED)) {
      const target = `docs/${found[1]}`;
      if (!read(target)) dead.push(`${file}:${index + 1}: no ${target}`);
      else words(target, line.slice(found.index + found[0].length).replace(/^`/, ''));
    }
  });
  return dead;
}

function main(root) {
  const files = execFileSync('git', ['-C', root, 'ls-files', '--cached', '--others', '--exclude-standard'], { encoding: 'utf8', maxBuffer: 1 << 28 })
    .split('\n')
    .filter((file) => /\.(md|rs|sh|mjs|ts|tsx|bash|css|json|toml|yaml|yml|txt)$/.test(file))
    .filter((file) => !/^(research|web\/src\/protocol\/generated|crates\/[\w-]+\/(cards|drafts|tests\/fixtures))\//.test(file))
    .filter((file) => !/^scripts\/(doc-links\.mjs|tests\/)/.test(file));
  const cache = new Map();
  const read = (file, only = false) => {
    if (only) return existsSync(path.join(root, file)) ? {} : null;
    if (!cache.has(file)) cache.set(file, existsSync(path.join(root, file)) ? targets(readFileSync(path.join(root, file), 'utf8')) : null);
    return cache.get(file);
  };
  const dead = files.filter((file) => existsSync(path.join(root, file))).flatMap((file) => {
    const source = readFileSync(path.join(root, file), 'utf8');
    return file.endsWith('.md') || source.includes('docs/') ? deadPointers(file, source, read) : [];
  });
  for (const line of dead) console.log(line);
  console.log(`doc-links: ${dead.length} dead of ${files.length} files`);
  return dead.length ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exit(main(path.resolve(process.argv[2] ?? path.join(path.dirname(fileURLToPath(import.meta.url)), '..'))));
}
