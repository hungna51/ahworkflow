// Usage: node tools/release/check-tag.mjs <tag> [--root <dir>] [--main <ref>] [--no-git]
// Fails (exit 1) unless the tag is `v<version>` of [workspace.package] in <root>/Cargo.toml
// and the tagged commit is on <main> (default origin/main). --no-git skips git: it reads the
// working tree's Cargo.toml and does not check the branch.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const argv = process.argv.slice(2);
const opts = { root: process.cwd(), main: 'origin/main', git: true };
const rest = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--root') opts.root = argv[++i];
  else if (argv[i] === '--main') opts.main = argv[++i];
  else if (argv[i] === '--no-git') opts.git = false;
  else rest.push(argv[i]);
}
const fail = (msg) => {
  console.error(`check-tag: ${msg}`);
  process.exit(1);
};

const tag = rest[0] ?? '';
const m = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(tag);
if (!m) fail(`tag ${JSON.stringify(tag)} không có dạng vX.Y.Z`);

const git = (...args) => spawnSync('git', args, { cwd: opts.root, encoding: 'utf8' });
// With git, read Cargo.toml as it is at the tagged commit; --no-git reads the working tree.
let commit = null;
let cargo;
if (opts.git) {
  const r = git('rev-list', '-n', '1', tag);
  if (r.status !== 0) fail(`không tìm thấy tag ${tag}: ${r.stderr.trim()}`);
  commit = r.stdout.trim();
  const shown = git('show', `${commit}:Cargo.toml`);
  if (shown.status !== 0) fail(`không đọc được Cargo.toml tại ${tag}: ${shown.stderr.trim()}`);
  cargo = shown.stdout;
} else {
  cargo = readFileSync(join(opts.root, 'Cargo.toml'), 'utf8');
}
const section = /\[workspace\.package\]([\s\S]*?)(?:\n\[|$)/.exec(cargo);
const version = section && /^\s*version\s*=\s*"([^"]+)"/m.exec(section[1])?.[1];
if (!version) fail('không đọc được version trong [workspace.package] của Cargo.toml');
if (version !== m[1]) fail(`tag ${tag} không khớp version ${version} trong Cargo.toml`);

if (commit) {
  const onMain = git('merge-base', '--is-ancestor', commit, opts.main);
  if (onMain.status !== 0) fail(`tag ${tag} không thuộc main (${opts.main})`);
}
console.log(`check-tag: ${tag} khớp version ${version}`);
