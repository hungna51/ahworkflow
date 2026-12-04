// Usage: node check-ui.mjs <file.html>   Exit code 1 when a rule from anti-slop/audit-001 regresses.
import fs from 'node:fs';

const html = fs.readFileSync(process.argv[2] ?? '', 'utf8');
const fails = [];
const check = (rule, ok, why) => { if (!ok) fails.push(`${rule}: ${why}`); };

check('R-02', !html.includes('\u2014'), 'em dash found');
check('R-40', !/<script[^>]+src="https?:[^"]*"(?![^>]*(defer|async))/i.test(html), 'third-party script without defer/async');
check('R-39', !/<(div|span)[^>]*role="tab"/.test(html), 'role="tab" on a div/span, put it on a <button>');
check('R-32', !/outline:\s*(none|0)\b/.test(html), 'outline removed');
check('R-32', /\.wire-group:focus-visible/.test(html) && /class="wire-group" tabindex="0"/.test(html), 'wires not keyboard reachable');
check('R-03', /@media \(pointer: coarse\)[\s\S]{0,300}min-height: 44px/.test(html), '44px touch rule missing');

const ids = new Set([...html.matchAll(/<label[^>]*\sfor="([^"]+)"/g)].map(m => m[1]));
for (const m of html.matchAll(/<(input|select|textarea)\b[^>]*>/g)) {
  const tag = m[0];
  if (/type="(hidden|range)"/.test(tag) && /aria-label/.test(tag)) continue;
  const id = /\sid="([^"]+)"/.exec(tag)?.[1];
  const before = html.slice(Math.max(0, m.index - 400), m.index);
  const wrapped = before.lastIndexOf('<label') > before.lastIndexOf('</label>');
  check('R-39', /aria-label=|aria-labelledby=/.test(tag) || (id && ids.has(id)) || wrapped, `field without label: ${tag.slice(0, 70)}`);
}

console.log(fails.length ? fails.join('\n') : 'ui checks: all passed');
process.exit(fails.length ? 1 : 0);
