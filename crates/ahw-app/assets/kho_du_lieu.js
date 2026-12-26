// G21: the map of points in the tab "Kho dữ liệu", drawn on #kd-ve. It places the points by itself
// and turns them in space, without a library. Rust sends { map, flat }, { state } and { press }; what is
// clicked goes back as { id } or { hub }.
const c = document.getElementById("kd-ve");
if (!c) return;
const box = c.parentElement, tip = box.querySelector(".kd-goi");
const HOME = { a: -0.8, b: -0.6, z: 1, px: 0, py: 0 };
let view = { ...HOME }, V = [], E = [], names = [], drawn = [], flat = false;
let S = { id: "", hub: null, color: false, off: [] };

// Points that hang together come close, the others keep away from each other.
function place(map) {
  names = map.nhom;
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
  for (let l = 0; l < 130; l++) {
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

function paint() {
  const w = c.clientWidth, h = c.clientHeight, k = devicePixelRatio || 1;
  if (!w || !h) return;
  c.width = w * k; c.height = h * k;
  const x = c.getContext("2d");
  x.scale(k, k);
  const st = getComputedStyle(c), col = t => st.getPropertyValue(t).trim();
  const accent = col("--accent-c"), text = col("--text"), muted = col("--text-muted"), ground = col("--surface"), green = col("--kt-c3");
  const colors = Array.from({ length: 7 }, (_, i) => col("--kd-g" + i));
  const chosen = V.findIndex(v => S.hub ? v.hub === S.hub : v.id !== undefined && v.id === S.id);
  const colorOf = (v, j) => j === chosen && !v.hub ? accent : v.hub ? (S.color ? text : green) : !S.color || v.g < 0 || v.g > 6 ? muted : colors[v.g];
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
  // A name that would lie over another one is left out.
  x.globalAlpha = 1; x.lineWidth = 4; x.strokeStyle = ground; x.fillStyle = text;
  const taken = [];
  for (const q of [...drawn].sort((a, b) => (b.j === chosen) - (a.j === chosen) || !!b.v.hub - !!a.v.hub || b.r - a.r)) {
    if (!(q.v.hub || q.j === chosen || near.has(q.j) && !S.hub || view.z > 2.4)) continue;
    const words = q.v.hub || q.v.ten;
    x.font = (q.v.hub || q.j === chosen ? "600 12px " : "11px ") + st.fontFamily;
    const W = x.measureText(words).width, o = { x: q.x + q.r + 4 + W > w - 4 ? q.x - q.r - 4 - W : q.x + q.r + 4, y: q.y - 7, w: W, h: 14 };
    if (taken.some(p => o.x < p.x + p.w && p.x < o.x + o.w && o.y < p.y + p.h && p.y < o.y + o.h)) continue;
    taken.push(o); x.strokeText(words, o.x, q.y + 4); x.fillText(words, o.x, q.y + 4);
  }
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
  tip.textContent = [q.v.hub || q.v.ten, names[q.v.g], q.v.co ? q.v.co + " đơn" : q.v.n + " đường nối"].filter(Boolean).join(" · ");
  tip.hidden = false;
  tip.style.left = Math.max(4, Math.min(q.x + 14, box.clientWidth - tip.offsetWidth - 6)) + "px";
  tip.style.top = Math.max(4, q.y - 26) + "px";
});
c.addEventListener("pointerleave", () => { tip.hidden = true; });
c.addEventListener("pointercancel", () => { held = null; });
c.addEventListener("pointerup", e => {
  const moved = held?.d ?? 9;
  held = null;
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
    if (m.flat !== flat) view = { ...HOME };
    flat = m.flat;
    place(m.map);
    tip.hidden = true;
  }
  if (m.state) S = m.state;
  if (m.press === "0") view = { ...HOME };
  else if (m.press) view.z = Math.max(0.5, Math.min(9, view.z * (m.press === "+" ? 1.3 : 1 / 1.3)));
  paint();
}
