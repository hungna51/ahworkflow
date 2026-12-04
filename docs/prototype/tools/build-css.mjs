// Usage: node build-css.mjs <path-to-html>
// Builds Tailwind v3 CSS from the classes used in the HTML and inlines it as <style id="tw-static">,
// replacing the runtime Tailwind script so the page renders without a third-party script or network.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const html = path.resolve(process.argv[2] ?? '');
if (!fs.existsSync(html)) { console.error('usage: node build-css.mjs <file.html>'); process.exit(1); }
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'twb-'));
fs.writeFileSync(path.join(tmp, 'in.css'), '@tailwind base;@tailwind components;@tailwind utilities;');
// Build from a copy that no longer holds the previous output, so stale classes cannot survive.
const src = fs.readFileSync(html, 'utf8').replace(/<style id="tw-static">[\s\S]*?<\/style>\s*/, '');
const srcFile = path.join(tmp, 'src.html');
fs.writeFileSync(srcFile, src);
execFileSync('npx', ['--yes', 'tailwindcss@3.4.17', '-i', path.join(tmp, 'in.css'), '-o', path.join(tmp, 'out.css'),
  '--content', srcFile, '--minify'], { stdio: 'inherit', shell: process.platform === 'win32' });
const css = fs.readFileSync(path.join(tmp, 'out.css'), 'utf8');
const out = src
  .replace(/\s*<script src="https:\/\/www\.gstatic\.com\/antigravity\/web\/dev\/tailwindcss\.min\.js"><\/script>/, '')
  .replace('<style>', () => `<style id="tw-static">${css}</style>\n  <style>`);
fs.writeFileSync(html, out);
console.log(`inlined ${css.length} bytes of CSS into ${html}`);
