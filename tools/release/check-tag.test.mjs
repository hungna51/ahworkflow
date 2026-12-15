// G6 U-19, U-20: check-tag.mjs. Run: node --test tools/release/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = join(dirname(fileURLToPath(import.meta.url)), 'check-tag.mjs');
const cargo = (v) => `[workspace]\nmembers = []\n\n[workspace.package]\nversion = "${v}"\n`;

function run(args, cwd) {
  return spawnSync(process.execPath, [script, ...args], { encoding: 'utf8', cwd });
}
function repo(version) {
  const dir = mkdtempSync(join(tmpdir(), 'ahw-tag-'));
  writeFileSync(join(dir, 'Cargo.toml'), cargo(version));
  return dir;
}
function git(dir, ...args) {
  const r = spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', ...args], { cwd: dir, encoding: 'utf8' });
  assert.equal(r.status, 0, `git ${args.join(' ')}: ${r.stderr}`);
  return r.stdout;
}

test('U-19: tag matching the workspace version passes', () => {
  const dir = repo('0.1.0');
  const r = run(['v0.1.0', '--root', dir, '--no-git']);
  assert.equal(r.status, 0, r.stderr);
});

test('U-19: a different number fails and names both numbers', () => {
  const dir = repo('0.1.0');
  const r = run(['v0.1.1', '--root', dir, '--no-git']);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /0\.1\.1/);
  assert.match(r.stderr, /0\.1\.0/);
});

test('U-19: no v prefix or not SemVer fails', () => {
  const dir = repo('0.1.0');
  for (const tag of ['0.1.0', 'v0.1', 'vx.y.z', 'v0.1.0.0', '']) {
    const r = run([tag, '--root', dir, '--no-git']);
    assert.equal(r.status, 1, `tag ${JSON.stringify(tag)} was accepted`);
  }
});

test('U-20: a tag on main passes, a tag only on another branch fails with "không thuộc main"', () => {
  const dir = repo('0.1.0');
  git(dir, 'init', '-b', 'main');
  git(dir, 'add', '.');
  git(dir, 'commit', '-m', 'one');
  git(dir, 'tag', 'v0.1.0');
  git(dir, 'checkout', '-b', 'side');
  writeFileSync(join(dir, 'Cargo.toml'), cargo('0.1.1'));
  git(dir, 'commit', '-am', 'two');
  git(dir, 'tag', 'v0.1.1');

  const ok = run(['v0.1.0', '--root', dir, '--main', 'main']);
  assert.equal(ok.status, 0, ok.stderr);

  // Cargo.toml on the checked-out branch says 0.1.1, so only the branch rule can fail here.
  const bad = run(['v0.1.1', '--root', dir, '--main', 'main']);
  assert.equal(bad.status, 1);
  assert.match(bad.stderr, /không thuộc main/);
});
