// Run: node --test tools/folder-map/
import assert from 'node:assert/strict';
import test from 'node:test';
import { buildTree, openQuestions, phaseStep } from './build.mjs';

const draftSpec = 'Trạng thái: **NHÁP**.\n\n## Câu hỏi mở (cần chốt)\n\n1. **A.** x\n2. **B.** y\n';

test('open questions are counted only under their heading', () => {
  assert.equal(openQuestions(draftSpec), 2);
  assert.equal(openQuestions('## Khác\n1. a\n## Câu hỏi mở\n\n## Sau\n1. b\n'), 0);
});

test('phase step follows the step files', () => {
  assert.deepEqual(phaseStep({}), { from: 1, to: 1, why: 'chưa có spec.md' });
  assert.equal(phaseStep({ 'spec.md': draftSpec }).why, 'spec nháp, còn 2 câu hỏi mở');
  assert.equal(phaseStep({ 'spec.md': 'done' }).from, 3);
  assert.equal(phaseStep({ 'spec.md': '', 'plan.md': 'Trạng thái: NHÁP' }).from, 3);
  assert.equal(phaseStep({ 'spec.md': '', 'plan.md': '', 'checklist.md': '', 'tasks.md': '' }).from, 7);
  assert.equal(phaseStep({ 'tasks.md': '', 'tests.md': 'Trạng thái: **NHÁP**' }).from, 7);
  assert.equal(phaseStep({ 'tasks.md': '', 'tests.md': 'Trạng thái: **ĐÃ DUYỆT**' }).from, 8);
  assert.equal(phaseStep({ 'converge.md': '' }).from, 9);
});

test('tree marks have, draft and planned paths and inherits phases', () => {
  const tree = buildTree(
    ['a/x.rs', 'a/spec.md', 'README.md'],
    { 'a/': { phase: 'G1', note: 'A' }, 'a/tests/': { note: 'later' } },
    { 'a/plan.md': { note: 'plan' } },
    new Set(['a/spec.md']),
  );
  const [a, readme] = tree;
  assert.equal(a.path, 'a/');
  assert.equal(readme.status, 'have');
  const byName = Object.fromEntries(a.kids.map((k) => [k.name, k]));
  assert.deepEqual(Object.keys(byName), ['tests', 'plan.md', 'spec.md', 'x.rs']);
  assert.equal(byName.tests.status, 'soon');
  assert.equal(byName['plan.md'].status, 'soon');
  assert.equal(byName['spec.md'].status, 'draft');
  assert.equal(byName['x.rs'].phase, 'G1');
});
