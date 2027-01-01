'use strict';
// The page a phone or a tablet shows. Every word from the computer goes in as text, never as HTML.
// `window.AHW` is the bridge of the Android app: it keeps the key and asks for the finger.

const $ = s => document.querySelector(s);
const wide = matchMedia('(min-width:801px)');
const EVERY = 2000;
// The same as `Act::needs_finger` on the computer, which checks it.
const FINGER = new Set(['gui', 'cho_phep', 'hoi_phu_trach', 'lam_don', 'chay']);

const S = {
  tab: 'cho', id: null, work: null, view: 'log', lines: 200,
  look: null, lookV: null, one: null, oneV: null, oneOf: null,
  lost: false, at: null, busy: false, typed: {}, picks: {}, pics: {},
};

function h(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props ?? {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value' || k === 'disabled' || k === 'open') e[k] = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(9).filter(k => k !== null && k !== undefined && k !== false));
  return e;
}
const time = ms => ms ? new Date(ms).toLocaleTimeString('vi-VN', { hour: '2-digit', minute: '2-digit' }) : '';

// ---- Talking to the computer

class Told extends Error {
  constructor(words, status) { super(words); this.status = status; }
}
async function post(path, body, more) {
  const stop = new AbortController();
  const late = setTimeout(() => stop.abort(), 20000);
  let r;
  try {
    r = await fetch(path, {
      method: 'POST', body, signal: stop.signal,
      headers: { Authorization: 'Bearer ' + window.AHW.khoa(), ...more },
    });
  } catch {
    throw new Told('Không nối được máy tính.', 0);
  } finally {
    clearTimeout(late);
  }
  const said = await r.json().catch(() => ({}));
  if (r.ok) return said;
  if (r.status === 401) window.AHW.roi();
  throw new Told(said.loi ?? 'Máy tính không trả lời được.', r.status);
}

let signing = 0;
const waits = new Map();
window.ahwKy = (n, signature) => {
  const done = waits.get(n);
  waits.delete(n);
  done?.(signature);
};
function sign(text) {
  return new Promise((good, bad) => {
    const n = ++signing;
    waits.set(n, s => s ? good(s) : bad(new Told('Chưa xác nhận vân tay, chưa làm gì.', 403)));
    window.AHW.ky(n, text);
  });
}

async function act(what, said) {
  if (S.busy || S.lost) return false;
  S.busy = true;
  draw();
  let done = false;
  try {
    const body = JSON.stringify(what);
    const more = {};
    if (FINGER.has(what.viec)) {
      const { so } = await post('/api/so', '{}');
      more['X-AHW-So'] = so;
      more['X-AHW-Ky'] = await sign(so + '\n' + body);
    }
    await post('/api/lam', body, more);
    toast(said);
    done = true;
  } catch (e) {
    // The command may have arrived although its answer did not.
    toast(e.status === 0 && what.viec !== 'nhan' ? 'Mất kết nối giữa chừng. Xem lại danh sách trước khi bấm lại.' : e.message);
  }
  S.busy = false;
  await look();
  return done;
}

let looking = false;
async function look() {
  if (looking) return;
  looking = true;
  try {
    const all = await post('/api/xem', JSON.stringify({ v: S.lookV }));
    if (!all.nguyen) S.look = all;
    S.lookV = all.v;
    if (S.id) {
      const id = S.id, dong = S.lines;
      const had = S.oneOf === id + dong ? S.oneV : null;
      try {
        const one = await post('/api/phien', JSON.stringify({ id, dong, v: had }));
        if (S.id === id) {
          if (!one.nguyen) S.one = one;
          S.oneV = one.v;
          S.oneOf = id + dong;
        }
      } catch (e) {
        if (e.status !== 409) throw e;
        if (S.id === id) { S.id = null; S.one = null; toast(e.message); }
      }
    }
    S.lost = false;
    S.at = Date.now();
  } catch {
    S.lost = true;
  }
  looking = false;
  draw();
}

// ---- Parts

let timer;
function toast(words) {
  $('#toast').textContent = words;
  clearTimeout(timer);
  timer = setTimeout(() => { $('#toast').textContent = ''; }, 5000);
}
function ask(title, body, yes, go, kind) {
  const d = $('#dlg');
  d.className = '';
  d.replaceChildren(
    h('h2', { id: 'dlg-title' }, title), ...body,
    h('div', { class: 'row' },
      h('button', { type: 'button', onclick: () => d.close() }, 'Quay lại'),
      h('button', { type: 'button', class: kind ?? 'primary', onclick: () => { if (go() !== false) d.close(); } }, yes)));
  d.showModal();
}
const off = () => S.busy || S.lost;
const button = (words, go, cls) => h('button', { type: 'button', class: cls, disabled: off(), onclick: go }, words);

function picture(id, name, alt) {
  const key = id + '\n' + name;
  const img = h('img', { alt: alt ?? name });
  const put = url => { img.src = url; };
  if (S.pics[key]) put(S.pics[key]);
  else {
    S.pics[key] = '';
    post('/api/hinh', JSON.stringify({ id, ten: name }))
      .then(r => { S.pics[key] = r.hinh; put(r.hinh); draw(); })
      .catch(() => { delete S.pics[key]; });
  }
  return h('button', { type: 'button', 'aria-label': 'Phóng to ' + (alt ?? name), onclick: () => see(S.pics[key], alt ?? name) }, img);
}
function see(url, alt) {
  if (!url) return;
  const d = $('#dlg');
  const img = h('img', { src: url, alt, onclick: () => img.classList.toggle('zoom') });
  d.className = 'big';
  d.replaceChildren(h('h2', { id: 'dlg-title', hidden: true }, alt), h('div', { class: 'see' }, img),
    h('button', { type: 'button', class: 'full', onclick: () => d.close() }, 'Đóng hình'));
  d.showModal();
}

function sendCard(w, g) {
  const send = () => act({ viec: 'gui', id: w.id, gui: g.id }, 'Đã gửi.');
  return h('article', { class: 'card' },
    h('h2', null, `${w.ten}: ${g.ten}`),
    g.canh_bao && h('p', { class: 'danger', role: 'alert' }, g.canh_bao),
    g.hinh.length > 0 && h('div', { class: 'pics' }, g.hinh.map(n => picture(w.id, n))),
    h('dl', { class: 'facts' },
      h('dt', null, 'Gửi tới'), h('dd', null, g.toi.join(', ') || 'Không tag ai'),
      h('dt', null, 'Tin'), h('dd', null, g.tin),
      h('dt', null, 'Tệp'), h('dd', null, g.tep.join(', ') || 'Không có'),
      h('dt', null, 'Đổi cột'), h('dd', null, g.cot.join(', ') || 'Không đổi')),
    h('div', { class: 'row' },
      button('Bỏ', () => ask('Bỏ lần gửi này?', [h('p', null, 'Không gửi gì lên Teams.')], 'Bỏ', () => { act({ viec: 'bo_gui', id: w.id, gui: g.id }, 'Đã bỏ, chưa gửi gì.'); }, 'danger')),
      button('Gửi', send, 'primary')));
}

function typedBox(key, label) {
  return h('input', { type: 'text', 'aria-label': label, placeholder: label, autocomplete: 'off', 'data-key': key, value: S.typed[key] ?? '', oninput: e => { S.typed[key] = e.target.value; } });
}
function askCard(w, c) {
  const answer = chon => act({ viec: 'tra_loi', id: w.id, the: c.id, chon }, 'Đã trả lời, AI làm tiếp.');
  const owner = w.id.startsWith('don:') && button('Gửi người phụ trách trên Teams', () => act({ viec: 'hoi_phu_trach', id: w.id, the: c.id }, 'Đã chuyển cho người phụ trách.'));
  const pics = c.hinh.length > 0 && h('div', { class: 'pics' }, c.hinh.map(p => picture(w.id, p.ten, p.chu)));
  const option = (o, go, on) => h('button', { type: 'button', disabled: off(), 'aria-pressed': on === undefined ? null : String(on), onclick: go }, o.ten, o.mo_ta && h('div', { class: 'small muted' }, o.mo_ta));
  const key = i => `${c.id}/${i}`;
  const own = i => (S.typed[key(i)] ?? '').trim();
  if (c.cau.length === 1 && !c.cau[0].nhieu) {
    const q = c.cau[0];
    return h('article', { class: 'card' }, h('h2', null, `${w.ten}: AI hỏi`), h('p', null, q.hoi), pics,
      h('div', { class: 'stack' }, q.chon.map(o => option(o, () => answer([[o.ten]]))), owner),
      h('form', { class: 'inline gap', onsubmit: e => { e.preventDefault(); if (own(0)) answer([[own(0)]]); } },
        typedBox(key(0), 'Trả lời khác'), h('button', { disabled: off() }, 'Trả lời')));
  }
  const picks = S.picks[c.id] ??= c.cau.map(() => []);
  const full = () => c.cau.map((_, i) => [...picks[i], ...(own(i) ? [own(i)] : [])]);
  return h('article', { class: 'card' }, h('h2', null, `${w.ten}: AI hỏi ${c.cau.length} câu`), pics,
    c.cau.map((q, i) => h('section', null, h('h3', null, q.ten), h('p', null, q.hoi),
      h('div', { class: 'stack' }, q.chon.map(o => option(o, () => {
        const has = picks[i].includes(o.ten);
        picks[i] = has ? picks[i].filter(x => x !== o.ten) : q.nhieu ? [...picks[i], o.ten] : [o.ten];
        draw();
      }, picks[i].includes(o.ten)))),
      h('div', { class: 'gap' }, typedBox(key(i), 'Trả lời khác')))),
    h('div', { class: 'stack' }, owner),
    h('div', { class: 'row' }, button('Trả lời', () => {
      const all = full();
      const empty = all.findIndex(a => a.length === 0);
      if (empty >= 0) toast(`Câu ${empty + 1} chưa có câu trả lời.`);
      else answer(all);
    }, 'primary')));
}
function allowCard(w, c) {
  if (c.loai === 'khoa') return h('article', { class: 'card' }, h('h2', null, `${w.ten}: cần gõ khóa`), h('p', null, c.chu), h('p', { class: 'muted' }, 'Việc này làm trên máy tính.'));
  return h('article', { class: 'card' }, h('h2', null, `${w.ten}: AI xin phép`), h('p', null, c.ten), h('p', { class: 'muted' }, c.chu),
    h('div', { class: 'row' },
      button('Từ chối', () => act({ viec: 'tu_choi', id: w.id, the: c.id }, 'Đã từ chối.')),
      button('Cho phép', () => act({ viec: 'cho_phep', id: w.id, the: c.id }, 'Đã cho phép.'), 'primary')));
}
const stopButton = (id, cls) => button('Dừng phiên', () => act({ viec: 'dung', id }, 'Đã dừng phiên.'), 'danger ' + (cls ?? ''));
function watchCard(w, f) {
  return h('article', { class: 'card warned' }, h('h2', null, `${w.ten}: Canh đơn`), h('p', null, f.chu), h('p', { class: 'small muted' }, `Trích nhật ký: “${f.trich}”`),
    h('div', { class: 'row' }, button('Mở phiên', () => open(w.id)), stopButton(w.id)));
}
function matchCard(w) {
  return h('article', { class: 'card' }, h('h2', null, w.ten), h('p', null, w.chu),
    h('div', { class: 'row' },
      button('Bỏ qua', () => act({ viec: 'bo_qua', khop: w.id }, 'Đã bỏ qua.')),
      button('Chạy', () => act({ viec: 'chay', khop: w.id }, 'Đang chạy.'), 'primary')));
}
// Every thing that waits, each with its own key.
function works() {
  const out = [];
  // Someone may be waiting for an answer on an order; a job to start can wait.
  const all = S.look?.viec ?? [];
  for (const w of [...all.filter(w => w.loai !== 'khop'), ...all.filter(w => w.loai === 'khop')]) {
    const put = (k, title, make) => out.push({ key: w.id + '/' + k, name: w.ten, title, make });
    if (w.loai === 'khop') { put('khop', w.chu, () => matchCard(w)); continue; }
    for (const g of w.gui ?? []) put('g' + g.id, g.ten, () => sendCard(w, g));
    for (const c of w.the ?? []) put('t' + c.id, c.loai === 'hoi' ? c.cau[0].hoi : c.ten, () => c.loai === 'hoi' ? askCard(w, c) : allowCard(w, c));
    (w.canh ?? []).forEach((f, i) => put('c' + i, f.chu, () => watchCard(w, f)));
  }
  return out;
}

const DOT = { cho: 'warn', chay: 'run', hang: '', xong: 'ok' };
function bar(p) {
  if (!p.buoc || p.nhom === 'xong') return null;
  return h('span', { class: 'bar sub', 'aria-hidden': 'true' }, Array.from({ length: p.tong }, (_, i) =>
    h('i', { class: i + 1 < p.buoc ? 'past' : i + 1 > p.buoc ? '' : p.nhom === 'cho' ? 'hold' : p.nhom === 'chay' ? 'now' : 'past' })));
}
function sessionList() {
  const all = S.look?.phien ?? [];
  const many = k => all.filter(p => p.nhom === k).length;
  const row = p => h('li', null, h('button', {
    type: 'button', 'data-key': p.id, 'aria-current': p.id && p.id === S.id ? 'true' : null,
    onclick: () => p.id ? open(p.id) : p.khop && go('cho', p.khop + '/khop'),
  }, h('span', { class: 'dot ' + DOT[p.nhom] }), h('b', null, p.ten), h('span', { class: 'small muted' }, p.nhom === 'chay' && p.tu_ms ? 'từ ' + time(p.tu_ms) : p.quy_trinh), h('span', { class: 'sub small muted' }, p.chu), bar(p)));
  return [
    h('div', { class: 'sumline' }, h('b', null, `${many('chay')} chạy, ${many('cho') + many('hang')} chờ`), button('Làm đơn', newOrder)),
    [['cho', 'Chờ bạn'], ['chay', 'Đang chạy'], ['hang', 'Chờ tới lượt'], ['xong', 'Đã nghỉ']].filter(([k]) => many(k)).map(([k, t]) =>
      h('section', null, h('h2', null, t), h('ul', { class: 'list' }, all.filter(p => p.nhom === k).map(row)))),
    all.length === 0 && h('p', { class: 'muted gap' }, 'Chưa có phiên nào. Bấm Làm đơn để mở phiên bằng mã đơn.'),
  ];
}
function newOrder() {
  const box = h('input', { type: 'text', id: 'code', autocomplete: 'off', inputmode: 'numeric' });
  ask('Làm đơn', [h('p', null, h('label', { for: 'code' }, 'Mã đơn')), box], 'Làm đơn', () => {
    const ma = box.value.trim();
    if (!ma) { box.focus(); return false; }
    act({ viec: 'lam_don', ma }, `Đã mở phiên cho đơn ${ma}.`);
  });
}

const LOG_DOT = { ai: '', ban: '', ghi: '', loi: 'err' };
function logLine(l, i) {
  if (l.loai !== 'lenh') return h('li', null, h('span', { class: 'dot ' + LOG_DOT[l.loai] }), h('span', { class: l.loai === 'ghi' ? 'muted' : null }, l.loai === 'ban' && h('b', null, 'Bạn: '), l.chu));
  const dot = l.dat === null ? 'run' : l.dat ? 'ok' : 'err';
  return h('li', null, h('span', { class: 'dot ' + dot }), h('details', { 'data-key': 'l' + i },
    h('summary', null, h('b', null, l.chu), ' ', h('span', { class: 'muted' }, l.them)), h('pre', null, l.ket_qua ?? 'Chưa có kết quả.')));
}
const MARK = { xong: '✓', dang: '●', im: '–', sau: '○' };
function sessionPage(o) {
  const line = (S.look?.phien ?? []).find(p => p.id === o.id);
  const log = o.nhat_ky;
  const waiting = works().filter(w => w.key.startsWith(o.id + '/'));
  return [
    h('div', { class: 'card' },
      h('div', { class: 'link' }, h('span', { class: 'dot ' + (waiting.length ? 'warn' : o.chay ? 'run' : '') }), h('b', null, o.trang_thai)),
      line && h('p', null, line.chu), line && bar(line),
      line?.buoc && h('p', { class: 'small muted' }, `Bước ${line.buoc} trên ${line.tong}${line.tu_ms ? ', từ ' + time(line.tu_ms) : ''}`),
      o.bao && h('p', { class: 'danger', role: 'alert' }, o.bao)),
    waiting.length > 0 && h('button', { type: 'button', class: 'primary full', onclick: () => go('cho', waiting[0].key) }, `Xem ${waiting.length} việc chờ bạn`),
    o.buoc.length > 0 && h('div', { class: 'seg', role: 'group', 'aria-label': 'Cách xem' }, [['log', 'Nhật ký'], ['steps', 'Các bước']].map(([k, t]) =>
      h('button', { type: 'button', 'aria-pressed': String(S.view === k), onclick: () => { S.view = k; draw(); } }, t))),
    h('div', { class: 'both' + (o.buoc.length ? '' : ' plain'), 'data-view': o.buoc.length ? S.view : 'log' },
      h('div', { class: 'log-of' },
        log.truoc > 0 && S.lines < 1000 && h('button', { type: 'button', class: 'full gap', onclick: () => { S.lines = Math.min(1000, S.lines + 200); look(); } }, 'Xem phần trước'),
        h('ul', { class: 'log' }, log.dong.map((l, i) => logLine(l, log.truoc + i)), o.chay && h('li', null, h('span', { class: 'dot run' }), h('span', { class: 'muted' }, 'Đang chạy'))),
        log.dong.length === 0 && !o.chay && h('p', { class: 'muted' }, 'Phiên chưa có nhật ký.'),
        o.hang.map(t => h('p', { class: 'quote' }, h('span', { class: 'small muted' }, 'Xếp hàng: '), t))),
      o.buoc.length > 0 && h('div', { class: 'steps-of' }, h('h3', null, 'Các bước'), h('ol', { class: 'steps' }, o.buoc.map((b, i) =>
        h('li', { 'aria-current': b.dau === 'dang' ? 'step' : null }, h('span', { 'aria-hidden': 'true' }, MARK[b.dau]),
          h('span', { class: b.dau === 'im' || b.dau === 'sau' ? 'muted' : null }, `${i + 1}. ${b.ten}`),
          h('span', { class: 'small muted' }, b.dau === 'im' ? 'Không báo' : time(b.luc_ms))))))),
    o.chay && stopButton(o.id, 'full gap'),
  ];
}

// ---- Drawing

function open(id) {
  if (S.id !== id) { S.one = null; S.oneV = null; S.oneOf = null; S.lines = 200; $('#msg').value = S.typed[id] ?? ''; }
  S.tab = 'phien';
  S.id = id;
  draw();
  look();
}
function go(tab, work) {
  S.tab = tab;
  if (tab === 'cho') S.work = work ?? S.work;
  if (!wide.matches) S.id = null;
  draw();
}

// Puts new children in `box` and keeps what the user has open, where they are, and the focus.
// `newest`: shown for the first time, it starts at its end.
function fill(box, kids, key, newest) {
  const same = box.dataset.key === key;
  const bottom = same && box.scrollTop > 0 && box.scrollHeight - box.scrollTop - box.clientHeight < 80;
  const top = same ? box.scrollTop : 0;
  const opened = new Set([...box.querySelectorAll('details[open]')].map(d => d.dataset.key));
  const held = box.contains(document.activeElement) ? document.activeElement : null;
  const at = held && [...box.querySelectorAll('button,input,summary')].indexOf(held);
  const caret = held?.matches('input') ? [held.selectionStart, held.selectionEnd] : null;
  box.replaceChildren(...[kids].flat(9).filter(Boolean));
  box.dataset.key = key;
  if (same) for (const d of box.querySelectorAll('details')) d.open = opened.has(d.dataset.key);
  if (held && same) {
    const now = held.dataset.key ? box.querySelector(`input[data-key="${CSS.escape(held.dataset.key)}"]`) : null;
    const to = now ?? box.querySelectorAll('button,input,summary')[at];
    to?.focus({ preventScroll: true });
    if (caret && to?.matches('input')) to.setSelectionRange(...caret);
  }
  const end = same ? bottom && box.id === 'main' && S.tab === 'phien' : newest;
  box.scrollTop = end ? box.scrollHeight : top;
}

let composing = false;
let drawn = '';
function draw() {
  // Redrawing would break a Vietnamese word that is being typed.
  if (composing) return;
  const all = works();
  $('#net').className = 'dot ' + (S.lost ? 'err' : S.at ? 'ok' : '');
  $('#net-words').textContent = S.lost ? 'Mất kết nối' : S.at ? 'Máy đang bật' : 'Đang nối';
  $('#off').hidden = !S.lost;
  $('#off').textContent = S.at ? `Không nối được máy tính. Đang xem dữ liệu lúc ${time(S.at)}, các nút tạm khóa.` : 'Không nối được máy tính. Kiểm Tailscale trên điện thoại và máy tính đang bật.';
  $('#count').hidden = all.length === 0;
  $('#count').textContent = all.length;
  for (const b of document.querySelectorAll('#tabs button')) b.toggleAttribute('aria-current', b.dataset.tab === S.tab);
  if (wide.matches) {
    if (S.tab === 'phien') S.id ??= (S.look?.phien ?? []).find(p => p.nhom === 'chay' && p.id)?.id ?? (S.look?.phien ?? []).find(p => p.id)?.id ?? null;
    if (!all.some(w => w.key === S.work)) S.work = all[0]?.key ?? null;
  }
  const one = S.tab === 'phien' && S.id;
  const ready = one && S.one && S.oneOf?.startsWith(S.id) ? S.one : null;
  document.body.classList.toggle('one', S.tab === 'cho' || !!one);
  $('#back').hidden = !one;
  $('#title').textContent = one && !wide.matches ? ready?.ten ?? 'Phiên' : S.tab === 'cho' ? 'Chờ bạn' : 'Phiên';
  $('#composer').hidden = !ready;
  for (const e of $('#composer').elements) e.disabled = S.lost || (S.busy && e.matches('button'));

  // Nothing changed: what the user touches stays as it is.
  const now = JSON.stringify([S.tab, S.id, S.work, S.view, S.lost, S.busy, wide.matches, S.lookV, ready && S.oneV, S.picks, Object.keys(S.pics).length, Object.values(S.pics).filter(Boolean).length]);
  if (now === drawn) return;
  drawn = now;

  const empty = h('div', { class: 'card' }, h('h2', null, S.look ? 'Không còn việc nào chờ bạn' : 'Đang đọc từ máy tính'),
    S.look && h('p', { class: 'muted' }, 'Có việc mới thì hiện ở đây.'));
  if (S.tab === 'cho') {
    fill($('#list'), all.length ? h('ul', { class: 'list' }, all.map(w => h('li', null,
      h('button', { type: 'button', 'aria-current': w.key === S.work ? 'true' : null, onclick: () => go('cho', w.key) },
        h('span', { class: 'dot warn' }), h('b', null, w.name), h('span'), h('span', { class: 'sub small muted' }, w.title))))) : h('p', { class: 'muted' }, 'Trống'), 'cho');
    const shown = wide.matches ? all.filter(w => w.key === S.work) : all;
    fill($('#main'), shown.length ? shown.map(w => w.make()) : empty, 'cho' + (wide.matches ? S.work : ''));
  } else {
    fill($('#list'), sessionList(), 'phien');
    fill($('#main'), ready ? [wide.matches && h('h2', null, ready.ten), h('div', { class: wide.matches ? 'gap' : null }, sessionPage(ready).flat(9).filter(Boolean))] : one ? h('p', { class: 'muted' }, 'Đang đọc phiên') : h('p', { class: 'muted' }, 'Chọn một phiên ở danh sách.'), 'p' + S.id + !!ready, ready?.chay);
  }
}

function start() {
  if (!window.AHW?.khoa()) {
    $('#title').textContent = 'AHWorkflow';
    $('#tabs').hidden = true;
    document.body.classList.add('one');
    $('#main').replaceChildren(h('div', { class: 'card' }, h('h2', null, 'Mở bằng ứng dụng AHWorkflow'), h('p', null, 'Trang này chỉ dùng được trong ứng dụng đã ghép. Trên máy tính, vào Cài đặt, trang Điện thoại để ghép.')));
    return;
  }
  $('#tabs').addEventListener('click', e => { const b = e.target.closest('button'); if (b) go(b.dataset.tab); });
  $('#back').addEventListener('click', () => { S.id = null; draw(); });
  $('#msg').addEventListener('input', e => { if (S.id) S.typed[S.id] = e.target.value; });
  $('#composer').addEventListener('submit', async e => {
    e.preventDefault();
    const id = S.id, chu = $('#msg').value.trim();
    if (!chu || !id) return;
    if (await act({ viec: 'nhan', id, chu }, 'Đã nhắn.')) {
      S.typed[id] = '';
      if (S.id === id) $('#msg').value = '';
    }
  });
  document.addEventListener('compositionstart', () => { composing = true; });
  document.addEventListener('compositionend', () => { composing = false; });
  wide.addEventListener('change', draw);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) look(); });
  // Android's back key: true when the page used it.
  window.ahwLui = () => {
    if ($('#dlg').open) { $('#dlg').close(); return true; }
    if (S.id && !wide.matches && S.tab === 'phien') { S.id = null; draw(); return true; }
    return false;
  };
  draw();
  look();
  setInterval(() => { if (!document.hidden) look(); }, EVERY);
}
start();
