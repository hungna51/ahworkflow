// Usage: node tools/release/make-latest-json.mjs --version <x.y.z> --installer <file> --sig <file>
//   --repo <owner/name> --prs <json file> [--first] [--date <rfc3339>] --out <file>
// Writes latest.json for the updater. --prs is `gh pr list --json number,title` of the PRs
// merged since the previous tag; only titles go into the notes, never PR bodies.
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { basename } from 'node:path';

const opts = { first: false };
const argv = process.argv.slice(2);
for (let i = 0; i < argv.length; i++) {
  const a = argv[i];
  if (a === '--first') opts.first = true;
  else if (a.startsWith('--')) opts[a.slice(2)] = argv[++i];
}
for (const k of ['version', 'installer', 'sig', 'repo', 'prs', 'out']) {
  if (!opts[k]) {
    console.error(`make-latest-json: thiếu --${k}`);
    process.exit(1);
  }
}

const installer = readFileSync(opts.installer);
const prs = JSON.parse(readFileSync(opts.prs, 'utf8'));
const notes = opts.first ? 'Bản đầu tiên' : prs.map((p) => `- ${p.title}`).join('\n');
const date = opts.date ?? new Date().toISOString().replace(/\.\d+Z$/, 'Z');

const latest = {
  version: opts.version,
  pub_date: date,
  notes,
  url: `https://github.com/${opts.repo}/releases/download/v${opts.version}/${basename(opts.installer)}`,
  sha256: createHash('sha256').update(installer).digest('hex'),
  signature: readFileSync(opts.sig, 'utf8'),
};
writeFileSync(opts.out, JSON.stringify(latest, null, 2) + '\n');
console.log(`make-latest-json: ${opts.out}`);
