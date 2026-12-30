// G21: the map of points in the tab "Kho dữ liệu", drawn on #kd-ve. It places the points by itself
// and turns them in space, without a library. Rust sends { map, flat, full }, { state } and { press }; what
// is clicked goes back as { id } or { hub }. `full`: all records, too many to join and to push apart one by
// one; the store then says where each stands (`o`).
const c = document.getElementById("kd-ve");
if (!c) return;
const box = c.parentElement, tip = box.querySelector(".kd-goi");
const HOME = { a: -0.8, b: -0.6, z: 1, px: 0, py: 0 };
let view = { ...HOME }, V = [], E = [], names = [], dyes = [], drawn = [], flat = false, full = false, at = new Map();
let S = { id: "", hub: null, color: false, off: [], near: [] };
const rest = () => new Promise(r => setTimeout(r));

// Points that hang together come close, the others keep away from each other.
async function place(map) {
  names = map.nhom; dyes = map.mau || [];
  V = map.diem.map((p, i) => {
    // The same points always start at the same places.
    const g = p.g + 1, r = 30 + 60 * Math.cbrt((i % 17) / 17), t = i * 2.399963, u = 1 - 2 * ((i * 0.618034) % 1), q = Math.sqrt(1 - u * u);
    return { ...p, x: 110 * Math.cos(g * 1.9) + r * q * Math.cos(t), y: 110 * Math.sin(g * 1.9) + r * q * Math.sin(t), z: flat ? 0 : 90 * Math.cos(g * 2.7) + r * u, n: 0 };
  });
  E = [];
  const link = (a, b, k) => { if (V[a] && V[b] && a !== b) { E.push({ a, b, k }); V[a].n++; V[b].n++; } };
  for (const e of map.canh) link(e.a, e.b, e.loai);
  const hubs = {}, m = V.length;
  for (let a = 0; a < m; a++) {
    const t = V[a].noi;
    if (!t) continue;
    if (!(t in hubs)) {
      const j = hubs[t] = V.length;
      V.push({ hub: t, g: -1, x: 200 * Math.cos(j), y: 200 * Math.sin(j * 2), z: flat ? 0 : 150 * Math.sin(j), n: 0 });
    }
    link(a, hubs[t], "hub");
  }
  let since = performance.now();
  for (let l = 0; l < 130; l++) {
    // The app must not stand still meanwhile.
    if (performance.now() - since > 40) { await rest(); since = performance.now(); }
    const step = 9 * (1 - l / 130) + 0.6;
    for (const v of V) v.fx = v.fy = v.fz = 0;
    for (let i = 0; i < V.length; i++) for (let j = i + 1; j < V.length; j++) {
      const p = V[i], q = V[j], x = p.x - q.x, y = p.y - q.y, z = p.z - q.z;
      const f = (p.hub && q.hub ? 26000 : p.hub || q.hub ? 2600 : 900) / (x * x + y * y + z * z + 30);
      p.fx += x * f; p.fy += y * f; p.fz += z * f; q.fx -= x * f; q.fy -= y * f; q.fz -= z * f;
    }
    for (const e of E) {
      const p = V[e.a], q = V[e.b], x = p.x - q.x, y = p.y - q.y, z = p.z - q.z, d = Math.hypot(x, y, z) || 1, hub = e.k === "hub";
      const f = (d - (hub ? 80 : 24)) / d * (hub ? 0.35 : 1.6) * 3;
      p.fx -= x * f; p.fy -= y * f; p.fz -= z * f; q.fx += x * f; q.fy += y * f; q.fz += z * f;
    }
    for (const v of V) {
      v.fx -= v.x * 0.9; v.fy -= v.y * 0.9; v.fz -= v.z * 0.9;
      const d = Math.hypot(v.fx, v.fy, v.fz) || 1, t = Math.min(d, step) / d;
      v.x += v.fx * t; v.y += v.fy * t; v.z += v.fz * t;
    }
  }
  const far = V.map(v => Math.hypot(v.x, v.y, v.z)).sort((a, b) => a - b)[Math.floor(V.length * 0.97)] || 1;
  for (const v of V) { const t = 215 / Math.max(far, Math.hypot(v.x, v.y, v.z)); v.x *= t; v.y *= t; v.z *= t; }
}

// All records: a ball for each large point, the largest in the middle, and in it each record where the store
// put it.
function placeAll(map) {
  names = map.nhom; dyes = map.mau || []; E = [];
  V = map.diem.map(p => ({ ...p, n: 0 }));
  at = new Map(V.map((v, i) => [v.id, i]));
  const of = new Map();
  for (const v of V) { const k = v.noi || ""; of.has(k) ? of.get(k).push(v) : of.set(k, [v]); }
  const balls = [...of].sort((a, b) => b[1].length - a[1].length);
  const size = n => 6 + 7 * Math.cbrt(n);
  const first = size(balls[0]?.[1].length ?? 0), put = [];
  // Made up from the number alone, so that the same map comes out each time.
  const any = i => { const f = Math.sin(i * 12.9898) * 43758.5453; return f - Math.floor(f); };
  balls.forEach(([k, all], j) => {
    const R = size(all.length), t = j * 2.399963, u = flat ? 0 : 0.92 * (1 - 2 * ((j * 0.618034) % 1)), q = Math.sqrt(1 - u * u);
    let far = j ? first + R + 6 : 0;
    // Farther out until it lies in no other ball.
    const spot = () => ({ x: far * q * Math.cos(t), y: far * q * Math.sin(t), z: far * u, R });
    let o = spot();
    while (put.some(p => Math.hypot(p.x - o.x, p.y - o.y, p.z - o.z) < (p.R + R) * 0.92)) { far += 6; o = spot(); }
    put.push(o);
    all.forEach((v, i) => {
      // Plates of one shape would lie on each other: each a little aside, the same way each time.
      const e = 6.2832 * any(i + 1), w = 1 - 2 * any(i + 0.5), h = Math.sqrt(1 - w * w), a = 0.07 * any(i + 0.25);
      let x, y, z;
      if (v.o) {
        [x, y, z] = v.o.map(n => n / 100);
        // The store's cube into a ball.
        const d = Math.hypot(x, y, z) || 1, m = Math.max(Math.abs(x), Math.abs(y), Math.abs(z)) / d;
        x = x * m + a * h * Math.cos(e); y = y * m + a * h * Math.sin(e); z = z * m + a * w;
      } else { const far = 0.75 + 5 * a; x = far * h * Math.cos(e); y = far * h * Math.sin(e); z = far * w; }
      v.x = o.x + R * x; v.y = o.y + R * y; v.z = flat ? 0 : o.z + R * z;
    });
    if (k) V.push({ hub: k, g: -1, x: o.x, y: o.y, z: flat ? 0 : o.z, n: all.length });
  });
  const out = V.map(v => Math.hypot(v.x, v.y, v.z)).sort((a, b) => a - b)[Math.floor(V.length * 0.985)] || 1;
  for (const v of V) { v.x *= 235 / out; v.y *= 235 / out; v.z *= 235 / out; }
}

// Many points: squares, one colour at a time, the far ones first. No line but those of the chosen one.
function paintAll(x, w, h, look) {
  const { accent, text, muted, ground, colorOf, chosen, st } = look;
  const a0 = flat ? 0 : view.a, b0 = flat ? 0 : view.b, ca = Math.cos(a0), sa = Math.sin(a0), cb = Math.cos(b0), sb = Math.sin(b0), scale = Math.min(w, h) / 490 * view.z;
  const off = new Set(S.off), only = S.hub, many = V.length;
  // shortcut: past 40,000 points some are left out while the hand turns the map; draw with WebGL if that shows.
  const skip = held && many > 40000 ? Math.ceil(many / 40000) : 1;
  const bands = [new Map(), new Map(), new Map()], P = [];
  const at2 = v => {
    const a = v.x * ca + v.z * sa, e = -v.x * sa + v.z * ca, b = v.y * cb - e * sb, d = v.y * sb + e * cb, f = 900 / (900 + d);
    return { x: w / 2 + view.px + a * f * scale, y: h / 2 + view.py + b * f * scale, d, f, v };
  };
  const dot = Math.max(1, Math.min(3.2, 26 / Math.sqrt(many) * 4)) * Math.sqrt(Math.max(0.6, view.z));
  for (let j = 0; j < many; j++) {
    const v = V[j];
    if (v.g >= 0 && off.has(v.g)) continue;
    if (skip > 1 && j % skip && !v.hub && j !== chosen) continue;
    const q = at2(v);
    q.j = j;
    if (q.x < -20 || q.y < -20 || q.x > w + 20 || q.y > h + 20) continue;
    q.r = v.hub ? (2.5 + Math.min(10, Math.cbrt(v.n) * 0.7)) * q.f : dot * q.f;
    P.push(q);
    if (v.hub || j === chosen) continue;
    const band = bands[q.d > 60 ? 0 : q.d > -60 ? 1 : 2], col = only && v.noi !== only ? "dim" : colorOf(v, j);
    band.has(col) ? band.get(col).push(q) : band.set(col, [q]);
  }
  bands.forEach((band, i) => {
    for (const [col, all] of band) {
      x.fillStyle = col === "dim" ? muted : col;
      x.globalAlpha = col === "dim" ? 0.12 : flat ? 0.75 : [0.35, 0.6, 0.9][i];
      for (const q of all) x.fillRect(q.x - q.r, q.y - q.r, q.r * 2, q.r * 2);
    }
  });
  const me = P.find(q => q.j === chosen), near = new Set();
  if (me && !me.v.hub) {
    const to = P.filter(q => q.v.hub && q.v.hub === me.v.noi);
    for (const id of S.near || []) { const j = at.get(id); if (j !== undefined && j !== chosen) { near.add(j); to.push({ ...at2(V[j]), like: true }); } }
    x.globalAlpha = 0.95; x.strokeStyle = accent; x.lineWidth = 1.6;
    for (const q of to) { x.setLineDash(q.like ? [4, 3] : []); x.beginPath(); x.moveTo(me.x, me.y); x.lineTo(q.x, q.y); x.stroke(); }
    x.setLineDash([]);
  }
  const big = P.filter(q => q.v.hub || q.j === chosen || near.has(q.j)).sort((a, b) => b.d - a.d);
  for (const q of big) {
    if (!q.v.hub) q.r = q.j === chosen ? 6 : 4;
    x.globalAlpha = only && q.v.hub && q.v.hub !== only ? 0.4 : 1;
    x.fillStyle = colorOf(q.v, q.j); x.beginPath(); x.arc(q.x, q.y, q.r, 0, 7); x.fill();
    x.lineWidth = q.j === chosen ? 2.5 : 1; x.strokeStyle = q.j === chosen ? text : ground; x.stroke();
  }
  drawn = P;
  label(x, w, big.sort((a, b) => (b.j === chosen) - (a.j === chosen) || !!b.v.hub - !!a.v.hub || b.v.n - a.v.n), look);
}

// A name that would lie over another one is left out. `S.names` false: no large point has its name but the chosen one.
function label(x, w, all, { text, ground, chosen, st }) {
  x.globalAlpha = 1; x.lineWidth = 4; x.strokeStyle = ground; x.fillStyle = text;
  const taken = [];
  for (const q of all) {
    if (q.v.hub && S.names === false && q.j !== chosen) continue;
    const words = q.v.hub || q.v.ten;
    x.font = (q.v.hub || q.j === chosen ? "600 12px " : "11px ") + st.fontFamily;
    const W = x.measureText(words).width, o = { x: q.x + q.r + 4 + W > w - 4 ? q.x - q.r - 4 - W : q.x + q.r + 4, y: q.y - 7, w: W, h: 14 };
    if (taken.some(p => o.x < p.x + p.w && p.x < o.x + o.w && o.y < p.y + p.h && p.y < o.y + o.h)) continue;
    taken.push(o); x.strokeText(words, o.x, q.y + 4); x.fillText(words, o.x, q.y + 4);
  }
}

function paint() {
  const w = c.clientWidth, h = c.clientHeight, k = devicePixelRatio || 1;
  if (!w || !h) return;
  c.width = w * k; c.height = h * k;
  const x = c.getContext("2d");
  x.scale(k, k);
  const st = getComputedStyle(c), col = t => st.getPropertyValue(t).trim();
  const accent = col("--accent-c"), text = col("--text"), muted = col("--text-muted"), ground = col("--surface"), green = col("--kt-c3");
  const colors = dyes.map(col);
  const chosen = full && !S.hub ? at.get(S.id) ?? -1 : V.findIndex(v => S.hub ? v.hub === S.hub : v.id !== undefined && v.id === S.id);
  const colorOf = (v, j) => j === chosen && !v.hub ? accent : v.hub ? (S.color ? text : green) : !S.color || v.g < 0 ? muted : colors[v.g] || muted;
  const look = { accent, text, muted, ground, colorOf, chosen, st };
  if (full) return paintAll(x, w, h, look);
  const a0 = flat ? 0 : view.a, b0 = flat ? 0 : view.b, ca = Math.cos(a0), sa = Math.sin(a0), cb = Math.cos(b0), sb = Math.sin(b0), scale = Math.min(w, h) / 490 * view.z;
  const P = V.map(v => {
    const a = v.x * ca + v.z * sa, e = -v.x * sa + v.z * ca, b = v.y * cb - e * sb, d = v.y * sb + e * cb, f = 900 / (900 + d);
    return { x: w / 2 + view.px + a * f * scale, y: h / 2 + view.py + b * f * scale, d, f, v, hidden: v.g >= 0 && S.off.includes(v.g) };
  });
  const near = new Set([chosen]);
  for (const e of E) { if (e.a === chosen) near.add(e.b); if (e.b === chosen) near.add(e.a); }
  for (const top of [false, true]) for (const e of E) {
    const a = P[e.a], b = P[e.b], on = e.a === chosen || e.b === chosen;
    if (a.hidden || b.hidden || on !== top) continue;
    x.setLineDash(e.k === "giong" ? [4, 3] : []);
    x.strokeStyle = on ? accent : muted;
    x.globalAlpha = on ? 0.95 : e.k === "hub" ? 0.13 : 0.34;
    x.lineWidth = on ? 1.6 : e.k === "goc" ? 1.8 : 0.9;
    x.beginPath(); x.moveTo(a.x, a.y); x.lineTo(b.x, b.y); x.stroke();
  }
  x.setLineDash([]);
  drawn = P.map((q, j) => ({ ...q, j })).filter(q => !q.hidden).sort((a, b) => b.d - a.d);
  const zoom = Math.sqrt(Math.max(0.8, view.z));
  for (const q of drawn) {
    const v = q.v, r = (v.hub ? 7 + Math.min(7, v.n / 9) : v.co ? 2.5 + Math.min(6, v.co * 0.9) : 3 + Math.min(4, v.n * 0.42)) * q.f * zoom * (q.j === chosen ? 1.25 : 1);
    const alpha = near.has(q.j) ? 1 : flat ? 0.85 : Math.max(0.45, Math.min(1, 0.82 - q.d / 700));
    q.r = r;
    x.fillStyle = colorOf(v, q.j);
    x.globalAlpha = alpha * 0.16; x.beginPath(); x.arc(q.x, q.y, r * 1.9, 0, 7); x.fill();
    x.globalAlpha = alpha; x.beginPath(); x.arc(q.x, q.y, r, 0, 7); x.fill();
    x.lineWidth = q.j === chosen ? 2.5 : 1; x.strokeStyle = q.j === chosen ? text : ground; x.stroke();
  }
  label(x, w, drawn.filter(q => q.v.hub || q.j === chosen || near.has(q.j) && !S.hub || view.z > 2.4)
    .sort((a, b) => (b.j === chosen) - (a.j === chosen) || !!b.v.hub - !!a.v.hub || b.r - a.r), look);
}

const under = e => {
  const m = c.getBoundingClientRect(), X = e.clientX - m.x, Y = e.clientY - m.y;
  let best = null, t = 8;
  for (const q of drawn) { const d = Math.hypot(q.x - X, q.y - Y) - q.r; if (d <= t) { t = d; best = q; } }
  return best;
};
const zoom = f => { view.z = Math.max(0.5, Math.min(9, view.z * f)); paint(); };
const turn = (a, b) => {
  if (flat) { view.px -= a * 125; view.py += b * 125; } else { view.a += a; view.b = Math.max(-1.5, Math.min(1.5, view.b + b)); }
  paint();
};
let held = null;
c.addEventListener("pointerdown", e => { held = { x: e.clientX, y: e.clientY, d: 0 }; c.setPointerCapture?.(e.pointerId); });
c.addEventListener("pointermove", e => {
  tip.hidden = true;
  if (held) {
    const a = e.clientX - held.x, b = e.clientY - held.y;
    held = { x: e.clientX, y: e.clientY, d: held.d + Math.abs(a) + Math.abs(b) };
    return turn(-a * 0.008, b * 0.008);
  }
  const q = under(e);
  c.style.cursor = q ? "pointer" : "";
  if (!q) return;
  const more = q.v.co ? q.v.co + " đơn" : !full ? q.v.n + " đường nối" : q.v.hub ? q.v.n.toLocaleString("vi") + " điểm" : "";
  tip.textContent = [q.v.hub || q.v.ten, names[q.v.g], more].filter(Boolean).join(" · ");
  tip.hidden = false;
  tip.style.left = Math.max(4, Math.min(q.x + 14, box.clientWidth - tip.offsetWidth - 6)) + "px";
  tip.style.top = Math.max(4, q.y - 26) + "px";
});
c.addEventListener("pointerleave", () => { tip.hidden = true; });
c.addEventListener("pointercancel", () => { held = null; paint(); });
c.addEventListener("pointerup", e => {
  const moved = held?.d ?? 9;
  held = null;
  if (moved >= 5) paint();
  const q = moved < 5 && under(e);
  if (q) dioxus.send(q.v.hub ? { hub: q.v.hub } : { id: q.v.id });
});
c.addEventListener("wheel", e => { e.preventDefault(); zoom(e.deltaY < 0 ? 1.15 : 1 / 1.15); }, { passive: false });
c.addEventListener("keydown", e => {
  const f = { ArrowLeft: () => turn(0.12, 0), ArrowRight: () => turn(-0.12, 0), ArrowUp: () => turn(0, -0.12), ArrowDown: () => turn(0, 0.12), "+": () => zoom(1.2), "=": () => zoom(1.2), "-": () => zoom(1 / 1.2) }[e.key];
  if (f) { e.preventDefault(); f(); }
});
new ResizeObserver(paint).observe(c);
const root = document.querySelector(".theme-dark, .theme-light");
if (root) new MutationObserver(paint).observe(root, { attributes: true, attributeFilter: ["class"] });

while (true) {
  const m = await dioxus.recv();
  if (m.map) {
    if (m.flat !== flat || !!m.full !== full) view = { ...HOME };
    flat = m.flat; full = !!m.full;
    full ? placeAll(m.map) : await place(m.map);
    tip.hidden = true;
  }
  if (m.state) S = m.state;
  if (m.press === "0") view = { ...HOME };
  else if (m.press) view.z = Math.max(0.5, Math.min(9, view.z * (m.press === "+" ? 1.3 : 1 / 1.3)));
  paint();
}
