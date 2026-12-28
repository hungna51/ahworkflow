// G28: dragging and motion of the Lịch page. It holds no data: a drop goes to Rust as
// { key, drop }, Ctrl+Z as { undo }, and what Rust then draws anew moves from where it was to where it is.
// Motion after Lucian UX/UI Prompt #470 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#470
const root = document.querySelector("[data-role=lc-page]");
if (!root || root.dataset.on) return;
root.dataset.on = "1";
// The page before this one is gone: its listeners go too.
window.lcOff?.abort();
const off = new AbortController(), signal = off.signal, air = root.querySelector("[data-air]");
window.lcOff = off;
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const SPRING = "cubic-bezier(.34,1.56,.64,1)", EASE = "cubic-bezier(.2,.8,.2,1)";
const board = () => root.querySelector("[data-board]")?.dataset.board;
let was = new Map(), shown = board(), fell = null, drag = null;

// A task of many days has many cards; its first one stands for it.
const cards = () => {
  const all = new Map();
  for (const e of root.querySelectorAll("[data-key]")) if (!all.has(e.dataset.key)) all.set(e.dataset.key, e);
  return all;
};
const keep = () => { was = new Map([...cards()].map(([k, e]) => [k, e.getBoundingClientRect()])); };

function fly(e, r, dx, dy) {
  const g = e.cloneNode(true);
  g.removeAttribute("data-key");
  g.setAttribute("aria-hidden", "true");
  g.tabIndex = -1;
  g.classList.add("lc-fly");
  Object.assign(g.style, { left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px" });
  air.append(g);
  e.style.visibility = "hidden";
  const end = () => { g.remove(); e.style.visibility = ""; };
  g.animate([{ transform: `translate(${dx}px,${dy}px) scale(1.04)` }, { transform: "none" }], { duration: 620, easing: SPRING }).onfinish = end;
  // A window that is hidden ends no animation.
  setTimeout(end, 700);
}

const seen = new MutationObserver(all => {
  if (all.every(m => air.contains(m.target))) return;
  const now = board(), same = now === shown;
  shown = now;
  // All measured first, then moved: one after the other lays the page out again for each card.
  const at = new Map([...cards()].map(([k, e]) => [k, [e, e.getBoundingClientRect()]]));
  if (same && !still()) {
    const moves = [];
    for (const [k, [e, b]] of at) {
      const a = was.get(k), mine = fell?.key === k;
      if (!a) continue;
      const from = mine ? { left: fell.x - b.width / 2, top: fell.y - 18 } : a;
      const dx = from.left - b.left, dy = from.top - b.top;
      if (Math.abs(dx) + Math.abs(dy) >= 1) moves.push([e, b, dx, dy, mine]);
    }
    for (const [e, b, dx, dy, mine] of moves) {
      if (mine) fly(e, b, dx, dy);
      // What is out of sight need not move.
      else if (b.bottom > 0 && b.top < innerHeight) e.animate([{ transform: `translate(${dx}px,${dy}px)` }, { transform: "none" }], { duration: 420, easing: EASE });
    }
  }
  if (same) fell = null;
  was = new Map([...at].map(([k, [, b]]) => [k, b]));
});
seen.observe(root, { childList: true, subtree: true });
signal.addEventListener("abort", () => seen.disconnect());
root.addEventListener("scroll", keep, true);
addEventListener("resize", keep, { signal });
keep();

const under = (x, y) => document.elementFromPoint(x, y)?.closest("[data-drop]");
const light = on => { for (const e of root.querySelectorAll(".lc-over")) e.classList.remove("lc-over"); on?.classList.add("lc-over"); };
function stop() {
  if (!drag) return;
  drag.ghost?.remove();
  drag.card.classList.remove("lc-held");
  light(null);
  drag = null;
}
root.addEventListener("pointerdown", e => {
  const card = e.target.closest("[data-key]");
  // A finger scrolls; it taps a card and picks in the form instead.
  if (!card || e.button !== 0 || e.pointerType === "touch") return;
  drag = { card, key: card.dataset.key, x: e.clientX, y: e.clientY, ghost: null };
});
addEventListener("pointermove", e => {
  if (!drag) return;
  if (!drag.ghost) {
    if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return;
    const r = drag.card.getBoundingClientRect(), g = drag.card.cloneNode(true);
    g.removeAttribute("data-key");
    g.classList.add("lc-fly");
    Object.assign(g.style, { left: "0", top: "0", width: r.width + "px", height: r.height + "px" });
    drag.dx = drag.x - r.left;
    drag.dy = drag.y - r.top;
    drag.ghost = g;
    air.append(g);
    drag.card.classList.add("lc-held");
  }
  drag.ghost.style.transform = `translate(${e.clientX - drag.dx}px,${e.clientY - drag.dy}px) rotate(1.5deg)`;
  light(under(e.clientX, e.clientY));
}, { signal });
addEventListener("pointerup", e => {
  if (!drag) return;
  const { key, ghost } = drag, to = ghost && under(e.clientX, e.clientY);
  if (ghost) {
    // The click that ends a drag opens nothing.
    const eat = c => { c.stopPropagation(); c.preventDefault(); };
    addEventListener("click", eat, { capture: true, once: true });
    setTimeout(() => removeEventListener("click", eat, true), 0);
  }
  stop();
  if (to && root.isConnected) {
    fell = { key, x: e.clientX, y: e.clientY };
    setTimeout(() => { fell = null; }, 1500);
    dioxus.send({ key, drop: to.dataset.drop });
  }
}, { signal });
addEventListener("pointercancel", stop, { signal });
addEventListener("blur", stop, { signal });
addEventListener("keydown", e => { if (e.key === "Escape" && drag?.ghost) { e.stopPropagation(); stop(); } }, { capture: true, signal });
// On the window: a form that closes leaves the focus nowhere on the page.
addEventListener("keydown", e => {
  if (!e.ctrlKey || e.shiftKey || e.key.toLowerCase() !== "z" || !root.isConnected) return;
  if (e.target.closest?.("input, textarea, select") || document.querySelector("[aria-modal=true]")) return;
  e.preventDefault();
  dioxus.send({ undo: true });
}, { signal });
await new Promise(() => {});
