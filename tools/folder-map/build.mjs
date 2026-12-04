// Usage: node tools/folder-map/build.mjs
// Regenerates the folder-map page (target/folder-map/index.html) from the tracked files in git,
// the step files under docs/specs/<phase>/, and the descriptions in docs/folder-map.json.
// A step file counts as a draft while it contains "Trạng thái: **NHÁP**" (any bold/spacing).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const DRAFT = /Trạng thái:\s*\**\s*NHÁP/i;

export const isDraft = (text) => DRAFT.test(text ?? '');

// Counts numbered items under the "## Câu hỏi mở" heading of a spec.
export function openQuestions(text) {
  const m = /^## Câu hỏi mở[^\n]*\n([\s\S]*?)(?=^## |(?![\s\S]))/m.exec(text ?? '');
  return m ? (m[1].match(/^\d+\.\s/gm) ?? []).length : 0;
}

// Where a phase stands in the 9-step workflow, judged from the step files in its docs/specs folder.
// files: { 'spec.md': text, ... } for the files that exist.
export function phaseStep(files) {
  const has = (f) => f in files;
  if (has('converge.md')) return { from: 9, to: 9, why: 'đã có converge.md' };
  if (has('tests.md')) return isDraft(files['tests.md'])
    ? { from: 7, to: 7, why: 'tests.md còn nháp, chờ QA duyệt' }
    : { from: 8, to: 8, why: 'test đã duyệt, đang làm theo thẻ trên board' };
  if (has('tasks.md')) return isDraft(files['tasks.md'])
    ? { from: 5, to: 6, why: 'tasks.md còn nháp' }
    : { from: 7, to: 8, why: 'đã có tasks.md, chưa có tests.md' };
  if (has('checklist.md')) return isDraft(files['checklist.md'])
    ? { from: 4, to: 4, why: 'checklist.md còn nháp, chờ QA duyệt' }
    : { from: 5, to: 5, why: 'checklist đã duyệt, chưa có tasks.md' };
  if (has('plan.md')) return isDraft(files['plan.md'])
    ? { from: 3, to: 3, why: 'plan.md còn nháp, chờ tech lead duyệt' }
    : { from: 4, to: 4, why: 'plan đã duyệt, chưa có checklist.md' };
  if (has('spec.md')) {
    if (!isDraft(files['spec.md'])) return { from: 3, to: 3, why: 'spec đã duyệt, chưa có plan.md' };
    const q = openQuestions(files['spec.md']);
    return { from: 1, to: 2, why: q ? `spec nháp, còn ${q} câu hỏi mở` : 'spec nháp, chờ PO duyệt' };
  }
  return { from: 1, to: 1, why: 'chưa có spec.md' };
}

// Builds the nested tree. tracked: repo-relative file paths; desc: folder-map.json "repo" map;
// extra: { path: {phase, note} } for planned paths not in desc. Directory keys end with "/".
export function buildTree(tracked, desc, extra = {}, drafts = new Set()) {
  const all = { ...extra, ...desc };
  const exists = (p) => (p.endsWith('/') ? tracked.some((f) => f.startsWith(p)) : tracked.includes(p));
  const root = { name: '', path: '', dir: true, kids: new Map() };
  const add = (p) => {
    const parts = p.replace(/\/$/, '').split('/');
    let node = root;
    parts.forEach((name, i) => {
      const dir = i < parts.length - 1 || p.endsWith('/');
      const key = parts.slice(0, i + 1).join('/') + (dir ? '/' : '');
      if (!node.kids.has(name)) node.kids.set(name, { name, path: key, dir, kids: new Map() });
      node = node.kids.get(name);
    });
  };
  [...tracked, ...Object.keys(all)].forEach(add);
  const finish = (node, phase) => {
    const d = all[node.path];
    const own = d?.phase ?? phase;
    const kids = [...node.kids.values()]
      .sort((a, b) => (b.dir - a.dir) || a.name.localeCompare(b.name))
      .map((k) => finish(k, own));
    const status = !exists(node.path) ? 'soon' : drafts.has(node.path) ? 'draft' : 'have';
    return { name: node.name, path: node.path, dir: node.dir, phase: own, note: d?.note ?? '', status, kids };
  };
  return finish(root, undefined).kids;
}

function main() {
  const git = (...a) => execFileSync('git', a, { encoding: 'utf8' }).trim();
  const root = git('rev-parse', '--show-toplevel');
  const read = (p) => fs.readFileSync(path.join(root, p), 'utf8');
  const map = JSON.parse(read('docs/folder-map.json'));
  const tracked = git('-C', root, 'ls-files').split('\n').filter(Boolean);

  // Every step file of every phase folder appears in the tree, so missing ones show as "sắp có".
  const specDirs = [...new Set(tracked.filter((f) => /^docs\/specs\/[^/]+\//.test(f)).map((f) => f.split('/').slice(0, 3).join('/') + '/'))];
  const extra = {};
  const drafts = new Set();
  const progress = {};
  for (const dir of specDirs) {
    const files = {};
    for (const s of map.steps.filter((s) => s.file)) {
      const p = dir + s.file;
      extra[p] ??= { note: `Bước ${s.n} ${s.name}: ${s.what}.` };
      if (tracked.includes(p)) files[s.file] = read(p);
      if (tracked.includes(p) && isDraft(files[s.file])) drafts.add(p);
    }
    progress[dir.split('/')[2].split('-')[0]] = { dir, ...phaseStep(files) };
  }

  const cur = map.phases.findIndex((p) => p.id === map.current_phase);
  if (cur < 0) throw new Error(`current_phase ${map.current_phase} is not in phases`);
  const data = {
    title: map.artifact.title,
    updated: new Date().toLocaleDateString('vi-VN', { day: '2-digit', month: '2-digit', year: 'numeric' }),
    sha: git('-C', root, 'rev-parse', '--short', 'HEAD'),
    phases: map.phases.map((p, i) => ({ ...p, state: i < cur ? 'done' : i === cur ? 'now' : 'next' })),
    current: { id: map.current_phase, ...(progress[map.current_phase] ?? phaseStep({})) },
    steps: map.steps,
    tree: buildTree(tracked, map.repo, extra, drafts),
    dataRoot: map.data_root,
    data: map.data,
    concepts: map.concepts,
  };
  // A file is covered by its own entry or by an entry for the folder it sits in.
  const undescribed = tracked.filter((f) => !map.repo[f] && !extra[f] && !map.repo[f.slice(0, f.lastIndexOf('/') + 1)]);
  if (undescribed.length) console.warn(`No description in docs/folder-map.json (inherits parent folder):\n  ${undescribed.join('\n  ')}`);

  const here = path.dirname(fileURLToPath(import.meta.url));
  const json = JSON.stringify(data).replace(/</g, '\\u003c');
  const html = fs.readFileSync(path.join(here, 'page.html'), 'utf8').replace('/*DATA*/null', () => json);
  const out = path.join(root, 'target', 'folder-map', 'index.html');
  fs.mkdirSync(path.dirname(out), { recursive: true });
  fs.writeFileSync(out, html);
  console.log(`Wrote ${out}\nPhase ${data.current.id}: step ${data.current.from}-${data.current.to} (${data.current.why}), commit ${data.sha}`);
  console.log(map.artifact.slug ? `Republish to artifact slug ${map.artifact.slug}` : 'No artifact slug in docs/folder-map.json yet: publish as new and record the slug.');
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) main();
