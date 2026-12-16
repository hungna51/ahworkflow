// G6 U-21: make-latest-json.mjs. Run: node --test tools/release/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, writeFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const script = join(here, 'make-latest-json.mjs');

const SIG = 'untrusted comment: x\nRUQexample\ntrusted comment: y\nexample2\n';
const PRS = [
  { number: 12, title: '✨ [feat] app: cập nhật tự động', body: 'THÂN PR DÀI KHÔNG ĐƯỢC VÀO GHI CHÚ <!-- sb:status -->' },
  { number: 13, title: '🐛 [fix] khay: nút X chỉ ẩn', body: 'another long body' },
];

function make(extra = [], prs = PRS) {
  const dir = mkdtempSync(join(tmpdir(), 'ahw-latest-'));
  const installer = Buffer.from('pretend installer bytes');
  writeFileSync(join(dir, 'AHWorkflow_0.1.1_x64-setup.exe'), installer);
  writeFileSync(join(dir, 'AHWorkflow_0.1.1_x64-setup.exe.minisig'), SIG);
  writeFileSync(join(dir, 'prs.json'), JSON.stringify(prs));
  const out = join(dir, 'latest.json');
  const r = spawnSync(process.execPath, [script,
    '--version', '0.1.1',
    '--installer', join(dir, 'AHWorkflow_0.1.1_x64-setup.exe'),
    '--sig', join(dir, 'AHWorkflow_0.1.1_x64-setup.exe.minisig'),
    '--repo', 'hungna51/ahworkflow',
    '--prs', join(dir, 'prs.json'),
    '--date', '2026-12-20T09:00:00Z',
    '--out', out, ...extra], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  return { json: JSON.parse(readFileSync(out, 'utf8')), installer };
}

test('U-21: every field is right', () => {
  const { json, installer } = make();
  assert.equal(json.version, '0.1.1');
  assert.equal(json.pub_date, '2026-12-20T09:00:00Z');
  assert.equal(json.url, 'https://github.com/hungna51/ahworkflow/releases/download/v0.1.1/AHWorkflow_0.1.1_x64-setup.exe');
  assert.equal(json.sha256, createHash('sha256').update(installer).digest('hex'));
  assert.equal(json.signature, SIG);
});

test('U-21: notes are one line per PR title and never a PR body', () => {
  const { json } = make();
  assert.equal(json.notes, '- ✨ [feat] app: cập nhật tự động\n- 🐛 [fix] khay: nút X chỉ ẩn');
  assert.ok(!json.notes.includes('THÂN PR'));
  assert.ok(!json.notes.includes('sb:'));
});

test('U-21: the first release says so', () => {
  const { json } = make(['--first'], []);
  assert.equal(json.notes, 'Bản đầu tiên');
});

test('U-21: same keys as the fixture the Rust Manifest test reads', () => {
  const { json } = make();
  const fixture = JSON.parse(readFileSync(join(here, 'fixtures', 'latest.json'), 'utf8'));
  assert.deepEqual(Object.keys(json).sort(), Object.keys(fixture).sort());
});
