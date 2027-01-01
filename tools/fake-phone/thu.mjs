// Drives the real app (debug build, fake Teams and Claude) through the phone's port, with a real key
// and real signatures. Nothing leaves the machine.
//   $t = "D:\dev\ahw-test-phone"                   # a folder of its own: its profile is written over
//   node tools\fake-phone\thu.mjs prepare $t
//   $env:AHW_FAKE_CLAUDE = (Resolve-Path tools\fake-claude\claude.cmd).Path
//   $env:AHW_PHONE_LOCAL = "1"                      # debug build: listens on 127.0.0.1, no Tailscale
//   $env:USERPROFILE = $t; & "$env:CARGO_TARGET_DIR\debug\ahw-app.exe"
//   node tools\fake-phone\thu.mjs run $t          # exit 1 when something is wrong
import crypto from 'node:crypto';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const [, , what, T] = process.argv;
if (!T) { console.error('usage: node thu.mjs prepare|run <test folder>'); process.exit(2); }
const R = fileURLToPath(new URL('../..', import.meta.url)), D = T + '/AHWorkflow';
const HOST = 'http://127.0.0.1:47110';
const wait = ms => new Promise(f => setTimeout(f, ms));
const sha = s => crypto.createHash('sha256').update(s).digest('hex');

if (what === 'prepare') {
  fs.mkdirSync(D + '/plugins', { recursive: true });
  fs.rmSync(D + '/plugins/fake-teams', { recursive: true, force: true });
  fs.cpSync(R + '/tools/fake-teams', D + '/plugins/fake-teams', { recursive: true });
  fs.mkdirSync(T + '/.claude/skills/ohta-lamdon', { recursive: true });
  fs.writeFileSync(T + '/.claude/skills/ohta-lamdon/SKILL.md', 'fake');
  const file = D + '/settings.json';
  const now = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
  fs.writeFileSync(file, JSON.stringify({ ...now, phone_on: true }));
  const { privateKey, publicKey } = crypto.generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const j = publicKey.export({ format: 'jwk' });
  const hex = b => Buffer.from(b, 'base64url').toString('hex').padStart(64, '0');
  const key = crypto.randomBytes(32).toString('hex');
  fs.writeFileSync(D + '/dien-thoai.json', JSON.stringify([{ id: 'thu', name: 'Máy thử', key_hash: sha(key), public_key: '04' + hex(j.x) + hex(j.y), paired_ms: Date.now() }]));
  fs.writeFileSync(T + '/khoa.json', JSON.stringify({ key, pem: privateKey.export({ type: 'pkcs8', format: 'pem' }) }));
  console.log('prepared');
  process.exit(0);
}

const mine = JSON.parse(fs.readFileSync(T + '/khoa.json', 'utf8'));
const post = async (p, body, more) => {
  const r = await fetch(HOST + p, { method: 'POST', body: typeof body === 'string' ? body : JSON.stringify(body), headers: { Authorization: 'Bearer thu.' + mine.key, ...more } });
  return { status: r.status, ...(await r.json().catch(() => ({}))) };
};
const act = async (what, finger) => {
  const body = JSON.stringify(what);
  if (!finger) return post('/api/lam', body);
  const { so } = await post('/api/so', '{}');
  const ky = crypto.sign('sha256', Buffer.from(so + '\n' + body), mine.pem).toString('hex');
  return post('/api/lam', body, { 'X-AHW-So': so, 'X-AHW-Ky': ky });
};
const results = [];
const ok = (n, c, more) => { results.push(!!c); console.log((c ? 'OK   ' : 'HONG ') + n + (c ? '' : '  ' + JSON.stringify(more)?.slice(0, 600))); };
const until = async (what, find, ms = 30000) => {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) {
    try { last = await post('/api/xem', '{}'); const f = find(last); if (f) return f; } catch (e) { last = String(e); }
    await wait(500);
  }
  console.log('HONG het gio: ' + what, JSON.stringify(last)?.slice(0, 900));
  results.push(false);
  return null;
};

const first = await until('cong mo', r => r.status === 200 && r, 60000);
if (!first) process.exit(1);
ok('cong tra loi', true);
ok('khong khoa bi tu choi', (await (await fetch(HOST + '/api/xem', { method: 'POST', body: '{}' })).status) === 401);
ok('lam don thieu van tay', (await act({ viec: 'lam_don', ma: 'AB-7' })).status === 403);
const missing = await act({ viec: 'lam_don', ma: 'KHONG-CO' }, true);
ok('ma don khong co', missing.status === 409 && /không thấy đơn/.test(missing.loi), missing);
const sly = await act({ viec: 'nhan', id: 'don:' + JSON.stringify(['fake-teams', 'Đơn thử', '7']), chu: '/ohta-lamdon AB-7' });
ok('nhan tin khong mo duoc phien', sly.status === 409, sly);
const began = await act({ viec: 'lam_don', ma: 'AB-7' }, true);
ok('lam don', began.status === 200, began);
const tell = post('/api/tin', '{}');
const asked = await until('the hoi', r => r.viec?.find(w => w.ten === 'AB-7' && w.the?.some(c => c.loai === 'hoi')));
if (asked) {
  const card = asked.the.find(c => c.loai === 'hoi');
  ok('hinh cua cau hoi', card.hinh.length > 0 && (await post('/api/hinh', { id: asked.id, ten: card.hinh[0].ten })).hinh?.startsWith('data:image'), card);
  const news = await post('/api/tin', '{}');
  const mine = news.tin.find(t => t.loai === 'duyet' && t.chu.includes('AB-7'));
  ok('thong bao chi co ma don', mine && !card.cau.some(q => mine.chu.includes(q.hoi)), news);
  const s = await post('/api/phien', { id: asked.id, dong: 200 });
  ok('nhat ky phien', s.status === 200 && s.nhat_ky.dong.length > 0 && s.ten === 'AB-7', s);
  const answer = card.cau.map(q => [q.chon[0].ten]);
  ok('tra loi', (await act({ viec: 'tra_loi', id: asked.id, the: card.id, chon: answer })).status === 200);
  const again = await act({ viec: 'tra_loi', id: asked.id, the: card.id, chon: answer });
  ok('tra loi lan hai bi tu choi', again.status === 409, again);
}
await tell;
const sends = await until('the gui', r => r.viec?.find(w => w.ten === 'AB-7' && w.gui?.length));
if (sends) {
  const g = sends.gui[0];
  ok('the gui du noi dung', g.toi.length > 0 && g.tin && g.ten, g);
  ok('gui thieu van tay', (await act({ viec: 'gui', id: sends.id, gui: g.id })).status === 403);
  const both = await Promise.all([act({ viec: 'gui', id: sends.id, gui: g.id }, true), act({ viec: 'gui', id: sends.id, gui: g.id }, true)]);
  console.log('     hai lan gui:', both.map(b => b.status + ' ' + (b.loi ?? '')).join(' | '));
  await wait(2500);
  const state = JSON.parse(fs.readFileSync(D + '/plugins/fake-teams/state.json', 'utf8'));
  const sent = state.tin.filter(t => JSON.stringify(t).includes(g.tin.split('\n')[0].slice(0, 20)));
  ok('dung mot tin', sent.length === 1, state.tin);
  const after = await post('/api/xem', '{}');
  ok('the gui bien mat', !after.viec.some(w => w.gui?.some(x => x.id === g.id)), after.viec);
}
const made = await act({ viec: 'chat_moi' });
ok('chat moi', made.status === 200 && made.id?.startsWith('chat:'), made);
if (made.id) {
  const said = await act({ viec: 'nhan', id: made.id, chu: 'xin chào' });
  ok('nhan tro ly', said.status === 200, said);
  await wait(4000);
  const c = await post('/api/phien', { id: made.id, dong: 50 });
  ok('tro ly tra loi', c.nhat_ky?.dong.some(l => l.loai === 'ai'), c);
}
const may = await post('/api/may', '{}');
ok('trang may', may.status === 200 && may.viec.some(v => v.chu.includes('Máy thử')), may);
ok('tu nhan thieu van tay', (await act({ viec: 'tu_nhan', bat: !may.tu_nhan })).status === 403);
ok('bat tu nhan', (await act({ viec: 'tu_nhan', bat: true }, true)).status === 200 && (await post('/api/may', '{}')).tu_nhan === true);
ok('tat tu nhan', (await act({ viec: 'tu_nhan', bat: false }, true)).status === 200 && (await post('/api/may', '{}')).tu_nhan === false);
const kho = await post('/api/kho', '{}');
ok('khong co kho thi noi ro', kho.status === 409 && !!kho.loi, kho);
const t0 = Date.now();
await post('/api/xem', '{}');
console.log('     mot lan doc danh sach: ' + (Date.now() - t0) + ' ms');
console.log(results.every(Boolean) ? 'TAT CA DAT ' + results.length : 'CO LOI');
process.exit(results.every(Boolean) ? 0 : 1);
