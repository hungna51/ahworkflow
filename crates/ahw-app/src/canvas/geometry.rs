//! Pure canvas math. Screen position = canvas position * zoom + pan.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const GRID: f64 = 10.0;
pub const MIN_ZOOM: f64 = 0.25;
pub const MAX_ZOOM: f64 = 3.0;

pub const BLOCK_WIDTH: f64 = 228.0;
const HEADER_HEIGHT: f64 = 56.0;
const PORT_PITCH: f64 = 20.0;
const MIN_WIRE_REACH: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn right(&self) -> f64 {
        self.x + self.w
    }

    fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// Sharing only an edge is not an overlap.
    fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
}

/// One press of the `+` or `-` button changes the zoom by this much (10 percentage points).
pub const ZOOM_STEP: f64 = 0.1;

pub fn clamp_zoom(zoom: f64) -> f64 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

/// The zoom as the toolbar shows it: 1.0 is 100.
pub fn zoom_percent(zoom: f64) -> u32 {
    (zoom * 100.0).round() as u32
}

/// Nearest grid line; halves go away from zero (15 -> 20, -15 -> -20). `+ 0.0` turns -0.0 into 0.0.
pub fn snap(v: f64) -> f64 {
    (v / GRID).round() * GRID + 0.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub pan: Point,
    pub zoom: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            pan: Point::new(0.0, 0.0),
            zoom: 1.0,
        }
    }
}

impl View {
    pub fn new(pan: Point, zoom: f64) -> Self {
        Self {
            pan,
            zoom: clamp_zoom(zoom),
        }
    }

    pub fn to_canvas(self, s: Point) -> Point {
        Point::new(
            (s.x - self.pan.x) / self.zoom,
            (s.y - self.pan.y) / self.zoom,
        )
    }

    pub fn to_screen(self, c: Point) -> Point {
        Point::new(c.x * self.zoom + self.pan.x, c.y * self.zoom + self.pan.y)
    }

    /// Multiply the zoom (clamped) while the canvas point under `cursor` stays under it.
    pub fn zoom_at(&self, cursor: Point, factor: f64) -> View {
        self.zoom_to(cursor, self.zoom * factor)
    }

    /// Set the zoom (clamped) while the canvas point under `cursor` stays under it.
    pub fn zoom_to(&self, cursor: Point, zoom: f64) -> View {
        let anchor = self.to_canvas(cursor);
        let zoom = clamp_zoom(zoom);
        View {
            pan: Point::new(cursor.x - anchor.x * zoom, cursor.y - anchor.y * zoom),
            zoom,
        }
    }

    /// Centre `blocks` in a `viewport` of (width, height) with `margin` on every side.
    /// An empty list gives zoom 100%. When even the minimum zoom is too big the blocks overflow.
    pub fn fit(blocks: &[Rect], viewport: (f64, f64), margin: f64) -> View {
        let Some(first) = blocks.first() else {
            return View::default();
        };
        let (mut left, mut top) = (first.x, first.y);
        let (mut right, mut bottom) = (first.right(), first.bottom());
        for b in blocks {
            left = left.min(b.x);
            top = top.min(b.y);
            right = right.max(b.right());
            bottom = bottom.max(b.bottom());
        }
        let (w, h) = (right - left, bottom - top);
        let (avail_w, avail_h) = (viewport.0 - 2.0 * margin, viewport.1 - 2.0 * margin);
        let zoom = clamp_zoom((avail_w / w).min(avail_h / h));
        View {
            pan: Point::new(
                (viewport.0 - w * zoom) / 2.0 - left * zoom,
                (viewport.1 - h * zoom) / 2.0 - top * zoom,
            ),
            zoom,
        }
    }
}

/// Size of a block with this many input and output ports.
pub fn block_size(inputs: usize, outputs: usize) -> (f64, f64) {
    let rows = inputs.max(outputs) as f64;
    (BLOCK_WIDTH, (HEADER_HEIGHT + rows * PORT_PITCH).max(60.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Input,
    Output,
}

/// Port `index` of a block whose top-left corner is `origin`: inputs sit on the left edge,
/// outputs on the right, spaced by a fixed pitch so a port's place depends only on its index.
pub fn port_position(origin: Point, side: Side, index: usize) -> Point {
    let x = match side {
        Side::Input => origin.x,
        Side::Output => origin.x + BLOCK_WIDTH,
    };
    Point::new(
        x,
        origin.y + HEADER_HEIGHT + PORT_PITCH * (index as f64 + 0.5),
    )
}

/// The port within `radius` of `cursor` (canvas coordinates), nearest first; the earlier one on a tie.
pub fn port_at<T: Copy>(
    cursor: Point,
    ports: impl IntoIterator<Item = (T, Point)>,
    radius: f64,
) -> Option<T> {
    let mut best: Option<(T, f64)> = None;
    for (id, p) in ports {
        let d = (p.x - cursor.x).hypot(p.y - cursor.y);
        if d <= radius && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((id, d));
        }
    }
    best.map(|(id, _)| id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub start: Point,
    pub c1: Point,
    pub c2: Point,
    pub end: Point,
}

impl Curve {
    pub fn at(&self, t: f64) -> Point {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        Point::new(
            a * self.start.x + b * self.c1.x + c * self.c2.x + d * self.end.x,
            a * self.start.y + b * self.c1.y + c * self.c2.y + d * self.end.y,
        )
    }
}

/// Wire from an output port to an input port. It leaves the output going right and enters the
/// input going right, so a wire running backwards loops around instead of folding.
pub fn wire_curve(from: Point, to: Point) -> Curve {
    let reach = ((to.x - from.x).abs() / 2.0).max(MIN_WIRE_REACH);
    Curve {
        start: from,
        c1: Point::new(from.x + reach, from.y),
        c2: Point::new(to.x - reach, to.y),
        end: to,
    }
}

/// A wire runs straight this far out of its output and into its input before it may turn.
pub const STUB: f64 = 14.0;
/// Radius of the rounded corners of a drawn wire.
pub const CORNER: f64 = 8.0;
/// Clear space kept between a wire and the blocks it goes around.
const CLEARANCE: f64 = 16.0;
/// Blocks this far past the box around a wire's two ends are left out of the path search.
const SEARCH_MARGIN: f64 = 120.0;
/// More blocks than this in that box and the wire takes the outer lane instead of a search.
const SEARCH_BLOCKS: usize = 12;
/// Cost of a turn in the search, in tenths of a pixel (0.6 grid steps).
const TURN_COST: i64 = 60;
const EPS: f64 = 1e-6;

/// One straight piece of a wire.
pub type Segment = (Point, Point);

/// A wire's path: corners from output to input, the middle of its length and the way it points there.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    pub mid: Point,
    /// Degrees at `mid`, 0 pointing right and 90 down (screen axes).
    pub angle: f64,
}

impl Route {
    fn new(points: Vec<Point>) -> Self {
        let mut points = tidy_points(points);
        if points.len() < 2 {
            points.extend(points.first().copied());
        }
        let mut left = points
            .windows(2)
            .map(|w| (w[1].x - w[0].x).abs() + (w[1].y - w[0].y).abs())
            .sum::<f64>()
            / 2.0;
        let (mut mid, mut angle) = (points[0], 0.0);
        for w in points.windows(2) {
            let len = (w[1].x - w[0].x).abs() + (w[1].y - w[0].y).abs();
            if left <= len {
                let t = if len > 0.0 { left / len } else { 0.0 };
                mid = Point::new(
                    w[0].x + (w[1].x - w[0].x) * t,
                    w[0].y + (w[1].y - w[0].y) * t,
                );
                angle = (w[1].y - w[0].y).atan2(w[1].x - w[0].x).to_degrees();
                break;
            }
            left -= len;
        }
        Self { points, mid, angle }
    }

    /// The pieces between the first and last: the ones another wire should keep off. The first
    /// and last run along the ports' own rows, which wires of one port share.
    pub fn lanes(&self) -> impl Iterator<Item = Segment> + '_ {
        let n = self.points.len();
        self.points
            .windows(2)
            .enumerate()
            .filter(move |(i, _)| *i > 0 && i + 2 < n)
            .map(|(_, w)| (w[0], w[1]))
    }
}

fn same(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < EPS && (a.y - b.y).abs() < EPS
}

/// Drops repeated points and the middle one of three in a row.
fn tidy_points(raw: Vec<Point>) -> Vec<Point> {
    let line = |a: Point, b: Point, c: Point| {
        ((a.x - b.x).abs() < EPS && (b.x - c.x).abs() < EPS)
            || ((a.y - b.y).abs() < EPS && (b.y - c.y).abs() < EPS)
    };
    let mut out: Vec<Point> = Vec::with_capacity(raw.len());
    for p in raw {
        if out.last().is_some_and(|&q| same(q, p)) {
            continue;
        }
        while out.len() >= 2 && line(out[out.len() - 2], out[out.len() - 1], p) {
            out.pop();
        }
        out.push(p);
    }
    out
}

/// Whether the straight piece `a`-`b` (horizontal or vertical) goes through the inside of `r`.
fn cuts(a: Point, b: Point, r: &Rect) -> bool {
    a.x.min(b.x) < r.right() - EPS
        && a.x.max(b.x) > r.x + EPS
        && a.y.min(b.y) < r.bottom() - EPS
        && a.y.max(b.y) > r.y + EPS
}

/// Whether `a`-`b` runs along `t` for some length.
fn shares_lane(a: Point, b: Point, t: &Segment) -> bool {
    let (c, d) = *t;
    let run = |lo: f64, hi: f64, lo2: f64, hi2: f64| lo.max(lo2) + EPS < hi.min(hi2);
    if [b.y - a.y, d.y - c.y, c.y - a.y]
        .iter()
        .all(|v| v.abs() < EPS)
    {
        return run(a.x.min(b.x), a.x.max(b.x), c.x.min(d.x), c.x.max(d.x));
    }
    if [b.x - a.x, d.x - c.x, c.x - a.x]
        .iter()
        .all(|v| v.abs() < EPS)
    {
        return run(a.y.min(b.y), a.y.max(b.y), c.y.min(d.y), c.y.max(d.y));
    }
    false
}

/// `blocks` grown by the wire clearance. A block a wire starts or ends at is not grown on the
/// side its port is on, so the wire can leave it.
fn keep_out(blocks: &[Rect], from: Point, to: Point) -> Vec<Rect> {
    let on =
        |edge: f64, p: Point, b: &Rect| (edge - p.x).abs() < EPS && p.y >= b.y && p.y <= b.bottom();
    blocks
        .iter()
        .map(|b| {
            let left = if on(b.x, to, b) { 0.0 } else { CLEARANCE };
            let right = if on(b.right(), from, b) {
                0.0
            } else {
                CLEARANCE
            };
            Rect {
                x: b.x - left,
                y: b.y - CLEARANCE,
                w: b.w + left + right,
                h: b.h + 2.0 * CLEARANCE,
            }
        })
        .collect()
}

/// Free of every block, and off the lanes already taken.
fn clear(points: &[Point], keep_out: &[Rect], taken: &[Segment]) -> bool {
    let n = points.len();
    points.windows(2).enumerate().all(|(i, w)| {
        keep_out.iter().all(|r| !cuts(w[0], w[1], r))
            && (i == 0 || i + 2 >= n || taken.iter().all(|t| !shares_lane(w[0], w[1], t)))
    })
}

/// The quick shapes of the prototype: one straight line, or three pieces with the upright one in
/// the middle or a little off it.
fn quick(from: Point, to: Point, keep_out: &[Rect], taken: &[Segment]) -> Option<Vec<Point>> {
    if to.x < from.x + 2.0 * STUB {
        return None;
    }
    let shapes: Vec<Vec<Point>> = if (from.y - to.y).abs() < EPS {
        vec![vec![from, to]]
    } else {
        let mid = (from.x + to.x) / 2.0;
        [0.0, 20.0, -20.0, 40.0, -40.0, 60.0, -60.0]
            .map(|off| {
                let x = (mid + off).clamp(from.x + STUB, to.x - STUB);
                vec![from, Point::new(x, from.y), Point::new(x, to.y), to]
            })
            .into()
    };
    shapes
        .into_iter()
        .map(tidy_points)
        .find(|p| clear(p, keep_out, taken))
}

/// Shortest path from `s` to `g` over the lines through the edges of the blocks near them, with
/// few turns and little use of lanes already taken. It leaves `s` and enters `g` going right.
fn search(s: Point, g: Point, keep_out: &[Rect], taken: &[Segment]) -> Option<Vec<Point>> {
    let reach = Rect {
        x: s.x.min(g.x) - SEARCH_MARGIN,
        y: s.y.min(g.y) - SEARCH_MARGIN,
        w: (s.x - g.x).abs() + 2.0 * SEARCH_MARGIN,
        h: (s.y - g.y).abs() + 2.0 * SEARCH_MARGIN,
    };
    let near: Vec<Rect> = keep_out
        .iter()
        .filter(|r| r.overlaps(&reach))
        .copied()
        .collect();
    if near.len() > SEARCH_BLOCKS {
        return None;
    }
    let taken: Vec<&Segment> = taken
        .iter()
        .filter(|t| {
            let b = Rect {
                x: t.0.x.min(t.1.x),
                y: t.0.y.min(t.1.y),
                w: (t.0.x - t.1.x).abs() + 1.0,
                h: (t.0.y - t.1.y).abs() + 1.0,
            };
            b.overlaps(&reach)
        })
        .collect();
    let lines = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < EPS);
        v
    };
    let xs = lines(
        [s.x, g.x]
            .into_iter()
            .chain(
                near.iter()
                    .flat_map(|r| [r.x - GRID, r.x, r.right(), r.right() + GRID]),
            )
            .collect(),
    );
    let ys = lines(
        [s.y, g.y]
            .into_iter()
            .chain(
                near.iter()
                    .flat_map(|r| [r.y - GRID, r.y, r.bottom(), r.bottom() + GRID]),
            )
            .collect(),
    );
    let at = |v: &[f64], x: f64| v.iter().position(|a| (a - x).abs() < EPS).unwrap_or(0);
    let nx = xs.len();
    // A state is a line crossing and the way the wire got there: right, left, down, up.
    let id = |x: usize, y: usize, d: usize| (y * nx + x) * 4 + d;
    let (goal_x, goal_y) = (at(&xs, g.x), at(&ys, g.y));
    let tenths = |v: f64| (v * 10.0).round() as i64;
    let rest = |x: usize, y: usize| tenths((xs[x] - g.x).abs() + (ys[y] - g.y).abs());
    let start = id(at(&xs, s.x), at(&ys, s.y), 0);
    let mut cost = vec![i64::MAX; nx * ys.len() * 4];
    let mut from = vec![usize::MAX; cost.len()];
    let mut heap = BinaryHeap::new();
    cost[start] = 0;
    heap.push(Reverse((
        rest(start / 4 % nx, start / 4 / nx),
        0_i64,
        start,
    )));
    while let Some(Reverse((_, so_far, state))) = heap.pop() {
        if so_far > cost[state] {
            continue;
        }
        let (dir, cell) = (state % 4, state / 4);
        let (x, y) = (cell % nx, cell / nx);
        if (x, y) == (goal_x, goal_y) && dir != 1 {
            let mut path = vec![];
            let mut cur = state;
            while cur != usize::MAX {
                path.push(Point::new(xs[cur / 4 % nx], ys[cur / 4 / nx]));
                cur = from[cur];
            }
            path.reverse();
            return Some(path);
        }
        for (next_dir, (dx, dy)) in [(1_isize, 0_isize), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .enumerate()
        {
            let (to_x, to_y) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
            // Turning back on itself is not a path.
            if next_dir == dir ^ 1 || to_x >= nx || to_y >= ys.len() {
                continue;
            }
            let (a, b) = (Point::new(xs[x], ys[y]), Point::new(xs[to_x], ys[to_y]));
            if near.iter().any(|r| cuts(a, b, r)) {
                continue;
            }
            let shared = taken.iter().any(|t| shares_lane(a, b, t));
            let step = tenths((b.x - a.x).abs() + (b.y - a.y).abs()) * if shared { 4 } else { 1 }
                + if next_dir == dir { 0 } else { TURN_COST };
            let to_state = id(to_x, to_y, next_dir);
            if so_far + step < cost[to_state] {
                cost[to_state] = so_far + step;
                from[to_state] = state;
                heap.push(Reverse((
                    so_far + step + rest(to_x, to_y),
                    so_far + step,
                    to_state,
                )));
            }
        }
    }
    None
}

/// Over or under every block in the way, whichever is shorter. It never fails, so a wire with no
/// other path still reaches its ends.
/// shortcut: the straight climbs at the two ends may cross a block; route those too if it shows.
fn around(from: Point, to: Point, keep_out: &[Rect]) -> Vec<Point> {
    let (s, g) = (
        Point::new(from.x + STUB, from.y),
        Point::new(to.x - STUB, to.y),
    );
    let top = keep_out.iter().fold(s.y.min(g.y), |m, r| m.min(r.y)) - GRID;
    let bottom = keep_out.iter().fold(s.y.max(g.y), |m, r| m.max(r.bottom())) + GRID;
    let lane =
        if (s.y - top).abs() + (g.y - top).abs() <= (bottom - s.y).abs() + (bottom - g.y).abs() {
            top
        } else {
            bottom
        };
    vec![from, s, Point::new(s.x, lane), Point::new(g.x, lane), g, to]
}

/// The path of a wire from output port `from` to input port `to`, square-cornered and clear of
/// `blocks` (every block of the workflow). It starts and ends with a run of at least [`STUB`]
/// going right. `taken` are the lanes of wires already drawn; a new wire keeps off them while
/// another way exists. A wire with no way through goes round the outside, never fails.
pub fn route_wire(from: Point, to: Point, blocks: &[Rect], taken: &[Segment]) -> Route {
    let keep_out = keep_out(blocks, from, to);
    let (s, g) = (
        Point::new(from.x + STUB, from.y),
        Point::new(to.x - STUB, to.y),
    );
    if let Some(points) = quick(from, to, &keep_out, taken) {
        return Route::new(points);
    }
    let found = search(s, g, &keep_out, taken).map(|mut path| {
        path.insert(0, from);
        path.push(to);
        tidy_points(path)
    });
    Route::new(
        found
            .filter(|p| clear(p, &keep_out, &[]))
            .unwrap_or_else(|| around(from, to, &keep_out)),
    )
}

/// SVG path through `points` with every corner rounded by at most `radius` (less where a piece
/// is short, so two corners never take more than the piece between them).
pub fn rounded_path(points: &[Point], radius: f64) -> String {
    let mut pts: Vec<Point> = Vec::with_capacity(points.len());
    for &p in points {
        if !pts.last().is_some_and(|&q| same(q, p)) {
            pts.push(p);
        }
    }
    let Some(first) = pts.first() else {
        return String::new();
    };
    let mut d = format!("M{:.1} {:.1}", first.x, first.y);
    for i in 1..pts.len() {
        let (p, prev) = (pts[i], pts[i - 1]);
        let Some(&next) = pts.get(i + 1) else {
            d += &format!("L{:.1} {:.1}", p.x, p.y);
            break;
        };
        let (len_in, len_out) = (dist(prev, p), dist(p, next));
        let r = radius.min(len_in / 2.0).min(len_out / 2.0);
        let (ux, uy) = ((p.x - prev.x) / len_in, (p.y - prev.y) / len_in);
        let (vx, vy) = ((next.x - p.x) / len_out, (next.y - p.y) / len_out);
        // Straight on: nothing to round.
        if (ux - vx).abs() < EPS && (uy - vy).abs() < EPS {
            d += &format!("L{:.1} {:.1}", p.x, p.y);
            continue;
        }
        d += &format!(
            "L{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}",
            p.x - ux * r,
            p.y - uy * r,
            p.x,
            p.y,
            p.x + vx * r,
            p.y + vy * r
        );
    }
    d
}

fn dist(a: Point, b: Point) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// Tidy: new top-left positions (same order as `blocks`) on the grid with no overlap.
/// Blocks keep their left-to-right order; one that would overlap a block to its left moves down.
pub fn tidy(blocks: &[Rect]) -> Vec<Point> {
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|&a, &b| {
        blocks[a]
            .x
            .total_cmp(&blocks[b].x)
            .then(blocks[a].y.total_cmp(&blocks[b].y))
    });
    let mut placed: Vec<Rect> = Vec::with_capacity(blocks.len());
    let mut out = vec![Point::new(0.0, 0.0); blocks.len()];
    for i in order {
        let mut r = Rect {
            x: snap(blocks[i].x),
            y: snap(blocks[i].y),
            ..blocks[i]
        };
        while let Some(hit) = placed.iter().find(|p| p.overlaps(&r)) {
            r.y = (hit.bottom() / GRID).ceil() * GRID + GRID;
        }
        out[i] = Point::new(r.x, r.y);
        placed.push(r);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn near(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < EPS && (a.y - b.y).abs() < EPS
    }

    fn views() -> Vec<View> {
        let pans = [p(0.0, 0.0), p(120.0, -80.0), p(-3000.5, 4500.25)];
        let zooms = [0.25, 0.5, 1.0, 1.7, 3.0];
        zooms
            .iter()
            .flat_map(|&z| pans.iter().map(move |&pan| View::new(pan, z)))
            .collect()
    }

    #[test]
    fn v19_01_screen_and_canvas_are_inverse() {
        for v in views() {
            for q in [p(0.0, 0.0), p(-37.5, 912.0), p(1e4, -1e4)] {
                assert!(near(v.to_screen(v.to_canvas(q)), q));
                assert!(near(v.to_canvas(v.to_screen(q)), q));
            }
        }
    }

    #[test]
    fn v19_02_zoom_at_cursor_keeps_the_point_under_it() {
        let cursor = p(333.0, 210.0);
        for v in views() {
            for factor in [0.5, 0.9, 1.1, 2.0, 100.0, 0.001] {
                let after = v.zoom_at(cursor, factor);
                assert!(near(after.to_canvas(cursor), v.to_canvas(cursor)));
            }
        }
    }

    // G2c step 5 (P-04): the `-`, percent and `+` buttons.
    #[test]
    fn p04_zoom_buttons_step_inside_the_limits_and_the_percent_resets_to_100() {
        let centre = p(400.0, 300.0);
        let v = View::new(p(30.0, 20.0), 1.0);

        let up = v.zoom_to(centre, v.zoom + ZOOM_STEP);
        assert_eq!(zoom_percent(up.zoom), 110);
        assert!(
            near(up.to_canvas(centre), v.to_canvas(centre)),
            "centre stays"
        );
        let down = v.zoom_to(centre, v.zoom - ZOOM_STEP);
        assert_eq!(zoom_percent(down.zoom), 90);

        let (mut hi, mut lo) = (v, v);
        for _ in 0..40 {
            hi = hi.zoom_to(centre, hi.zoom + ZOOM_STEP);
            lo = lo.zoom_to(centre, lo.zoom - ZOOM_STEP);
        }
        assert_eq!((zoom_percent(hi.zoom), zoom_percent(lo.zoom)), (300, 25));

        let far = View::new(p(-80.0, 5.0), 2.4);
        let back = far.zoom_to(centre, 1.0);
        assert_eq!((back.zoom, zoom_percent(back.zoom)), (1.0, 100));
        assert!(near(back.to_canvas(centre), far.to_canvas(centre)));

        assert_eq!(zoom_percent(1.234), 123);
        assert_eq!(zoom_percent(0.25), 25);
        assert_eq!(zoom_percent(3.0), 300);
    }

    #[test]
    fn v19_03_zoom_is_clamped() {
        let v = View::default();
        assert_eq!(v.zoom_at(p(0.0, 0.0), 1000.0).zoom, 3.0);
        assert_eq!(v.zoom_at(p(0.0, 0.0), 0.0001).zoom, 0.25);
        assert_eq!(v.zoom_at(p(0.0, 0.0), 1.5).zoom, 1.5);
        assert_eq!(View::new(p(0.0, 0.0), 9.0).zoom, 3.0);
        assert_eq!(View::new(p(0.0, 0.0), 0.0).zoom, 0.25);
    }

    #[test]
    fn v19_04_snap_to_the_10px_grid() {
        for (v, want) in [(14.0, 10.0), (15.0, 20.0), (0.0, 0.0), (-14.0, -10.0)] {
            assert_eq!(snap(v), want);
        }
        assert_eq!((snap(-16.0), snap(-15.0)), (-20.0, -20.0));
        assert!(snap(-4.0).is_sign_positive());
    }

    #[test]
    fn v19_05_ports_are_spread_down_the_edges_in_port_order() {
        let origin = p(100.0, 50.0);
        let (w, h) = block_size(4, 4);
        let at = |side, i| port_position(origin, side, i);
        for i in 0..4 {
            assert_eq!(at(Side::Input, i).x, origin.x);
            assert_eq!(at(Side::Output, i).x, origin.x + w);
            assert_eq!(at(Side::Input, i).y, at(Side::Output, i).y);
            assert!(at(Side::Input, i).y > origin.y && at(Side::Input, i).y < origin.y + h);
        }
        let step = at(Side::Input, 1).y - at(Side::Input, 0).y;
        assert!(step > 0.0);
        assert_eq!(at(Side::Input, 3).y - at(Side::Input, 2).y, step);
        assert_eq!(block_size(0, 0).1, 60.0);
        assert!(block_size(5, 1).1 > block_size(1, 1).1);
    }

    #[test]
    fn v19_06_port_under_the_cursor() {
        let ports = [
            ("a", p(0.0, 0.0)),
            ("b", p(10.0, 0.0)),
            ("c", p(100.0, 100.0)),
        ];
        assert_eq!(port_at(p(1.0, 1.0), ports, 12.0), Some("a"));
        assert_eq!(port_at(p(8.0, 0.0), ports, 12.0), Some("b"));
        assert_eq!(port_at(p(5.0, 0.0), ports, 12.0), Some("a"), "tie: first");
        assert_eq!(port_at(p(50.0, 50.0), ports, 12.0), None);
        assert_eq!(port_at(p(12.0, 0.0), ports, 2.0), Some("b"));
        assert_eq!(port_at(p(13.0, 0.0), ports, 2.0), None);
        assert_eq!(port_at::<u8>(p(0.0, 0.0), [], 12.0), None);
    }

    fn rect(x: f64, y: f64) -> Rect {
        let (w, h) = block_size(1, 2);
        Rect { x, y, w, h }
    }

    #[test]
    fn v19_07_fit_puts_every_block_inside_the_viewport_with_margin() {
        let blocks = [rect(-300.0, 40.0), rect(900.0, 600.0), rect(200.0, -100.0)];
        let margin = 24.0;
        for (vw, vh) in [(1000.0, 640.0), (480.0, 300.0), (1920.0, 1080.0)] {
            let v = View::fit(&blocks, (vw, vh), margin);
            for b in &blocks {
                let tl = v.to_screen(p(b.x, b.y));
                let br = v.to_screen(p(b.right(), b.bottom()));
                assert!(tl.x >= margin - EPS && tl.y >= margin - EPS);
                assert!(br.x <= vw - margin + EPS && br.y <= vh - margin + EPS);
            }
        }
        assert_eq!(View::fit(&[], (1000.0, 640.0), margin), View::default());
    }

    #[test]
    fn v19_08_wire_runs_from_output_to_input() {
        let (a, b) = (p(160.0, 70.0), p(400.0, 130.0));
        for (from, to) in [(a, b), (b, a), (a, a)] {
            let c = wire_curve(from, to);
            assert_eq!((c.start, c.end), (from, to));
            assert!(near(c.at(0.0), from) && near(c.at(1.0), to));
            assert!(
                c.c1.x > from.x && c.c2.x < to.x,
                "leaves right, enters left"
            );
        }
    }

    #[test]
    fn v19_09_tidy_snaps_without_overlap_and_keeps_left_to_right_order() {
        let blocks = [
            rect(303.0, 47.0),
            rect(14.0, 12.0),
            rect(16.0, 15.0), // lands on the block above after snapping
            rect(18.0, 22.0),
            rect(-95.0, -33.0),
        ];
        let out = tidy(&blocks);
        assert!(out.iter().all(|q| q.x % GRID == 0.0 && q.y % GRID == 0.0));
        let placed: Vec<Rect> = (0..blocks.len())
            .map(|i| Rect {
                x: out[i].x,
                y: out[i].y,
                ..blocks[i]
            })
            .collect();
        for (i, a) in placed.iter().enumerate() {
            assert!(placed[i + 1..].iter().all(|b| !a.overlaps(b)), "{a:?}");
        }
        let mut by_x: Vec<usize> = (0..blocks.len()).collect();
        by_x.sort_by(|&a, &b| blocks[a].x.total_cmp(&blocks[b].x));
        assert!(by_x.windows(2).all(|w| out[w[0]].x <= out[w[1]].x));
        // Already tidy and apart: nothing moves.
        assert_eq!(
            tidy(&[rect(0.0, 0.0), rect(300.0, 0.0)]),
            [p(0.0, 0.0), p(300.0, 0.0)]
        );
        assert!(tidy(&[]).is_empty());
    }

    #[test]
    fn b01_blocks_are_228_wide_with_ports_on_the_edges_and_grow_with_port_rows() {
        let origin = p(40.0, 20.0);
        assert_eq!(block_size(0, 0), (228.0, 60.0));
        assert_eq!(block_size(2, 3).0, 228.0);
        assert_eq!(port_position(origin, Side::Input, 1).x, origin.x);
        assert_eq!(port_position(origin, Side::Output, 1).x, origin.x + 228.0);
        assert!(block_size(3, 1).1 > block_size(2, 1).1);
        assert!(block_size(1, 4).1 > block_size(1, 3).1);
    }

    // G2c step 4 (W-01 to W-05): wires that turn at right angles and keep off the blocks.

    fn out_port(b: &Rect, i: usize) -> Point {
        port_position(p(b.x, b.y), Side::Output, i)
    }

    fn in_port(b: &Rect, i: usize) -> Point {
        port_position(p(b.x, b.y), Side::Input, i)
    }

    fn square(r: &Route) -> bool {
        r.points
            .windows(2)
            .all(|w| (w[0].x - w[1].x).abs() < EPS || (w[0].y - w[1].y).abs() < EPS)
    }

    fn grown(b: &Rect) -> Rect {
        Rect {
            x: b.x - 16.0,
            y: b.y - 16.0,
            w: b.w + 32.0,
            h: b.h + 32.0,
        }
    }

    /// No piece of `r` goes through the inside of `r`'s own block `b` or any of `others`.
    fn avoids(r: &Route, own: &[Rect], others: &[Rect]) -> bool {
        r.points.windows(2).all(|w| {
            own.iter().all(|b| !cuts(w[0], w[1], b))
                && others.iter().all(|b| !cuts(w[0], w[1], &grown(b)))
        })
    }

    fn ends(r: &Route, from: Point, to: Point) -> bool {
        r.points.first() == Some(&from) && r.points.last() == Some(&to)
    }

    #[test]
    fn w01_a_free_wire_is_square_and_runs_14_out_of_the_output_and_14_into_the_input() {
        let a = rect(0.0, 0.0);
        let from = out_port(&a, 0);
        for to in [
            p(from.x + 300.0, from.y),
            p(from.x + 300.0, from.y + 120.0),
            p(from.x + 300.0, from.y - 120.0),
            p(from.x + 28.0, from.y + 40.0),
        ] {
            let r = route_wire(from, to, &[], &[]);
            assert!(ends(&r, from, to) && square(&r), "{r:?}");
            assert_eq!(r.points[1].y, from.y, "leaves going right: {r:?}");
            assert!(r.points[1].x >= from.x + STUB - EPS, "{r:?}");
            let last = r.points[r.points.len() - 2];
            assert_eq!(last.y, to.y, "enters going right: {r:?}");
            assert!(last.x <= to.x - STUB + EPS, "{r:?}");
        }
        let r = route_wire(from, p(from.x + 300.0, from.y), &[], &[]);
        assert_eq!(r.points.len(), 2, "level ends: one straight line");
        assert_eq!(r.mid, p(from.x + 150.0, from.y));
        assert_eq!(r.angle, 0.0);
    }

    #[test]
    fn w02_a_wire_goes_round_the_blocks_between_its_ends() {
        let (a, b) = (rect(0.0, 0.0), rect(700.0, 0.0));
        let (from, to) = (out_port(&a, 0), in_port(&b, 0));
        let cases: [(&str, Vec<Rect>); 3] = [
            ("across", vec![rect(330.0, 20.0)]),
            ("upright", vec![rect(330.0, 120.0)]),
            (
                "side by side",
                vec![rect(330.0, -100.0), rect(330.0, 20.0), rect(330.0, 140.0)],
            ),
        ];
        for (name, mid) in cases {
            for (from, to) in [(from, to), (from, p(to.x, to.y + 300.0))] {
                let all: Vec<Rect> = [a, b].into_iter().chain(mid.clone()).collect();
                let r = route_wire(from, to, &all, &[]);
                assert!(ends(&r, from, to) && square(&r), "{name}: {r:?}");
                assert!(avoids(&r, &[a, b], &mid), "{name}: {r:?}");
            }
        }
    }

    #[test]
    fn w03_a_second_wire_keeps_off_the_lanes_of_the_first() {
        let (a, b) = (rect(0.0, 0.0), rect(700.0, 200.0));
        let (from, to) = (out_port(&a, 0), in_port(&b, 0));
        let wall = [rect(330.0, -60.0), rect(330.0, 60.0), rect(330.0, 180.0)];
        for mid in [vec![], wall.to_vec()] {
            let all: Vec<Rect> = [a, b].into_iter().chain(mid.clone()).collect();
            let first = route_wire(from, to, &all, &[]);
            let taken: Vec<Segment> = first.lanes().collect();
            let second = route_wire(from, to, &all, &taken);
            assert!(ends(&second, from, to) && square(&second), "{second:?}");
            assert!(avoids(&second, &[a, b], &mid), "{second:?}");
            for w in second.points.windows(2) {
                assert!(
                    !first
                        .points
                        .windows(2)
                        .any(|v| (v[0], v[1]) == (w[0], w[1])),
                    "same piece twice: {first:?} {second:?}"
                );
            }
            for lane in second.lanes() {
                assert!(
                    taken.iter().all(|t| !shares_lane(lane.0, lane.1, t)),
                    "{first:?} {second:?}"
                );
            }
        }
    }

    #[test]
    fn w04_a_wire_with_no_way_still_gets_a_path() {
        // The input is left of the output.
        let (a, b) = (rect(300.0, 0.0), rect(0.0, 200.0));
        let (from, to) = (out_port(&a, 0), in_port(&b, 0));
        let r = route_wire(from, to, &[a, b], &[]);
        assert!(ends(&r, from, to) && square(&r), "{r:?}");
        assert!(avoids(&r, &[a, b], &[]), "{r:?}");

        // The input is walled in: the blocks around it cover the way in.
        let b = rect(400.0, 100.0);
        let walls = [rect(250.0, 90.0), rect(330.0, 90.0), rect(250.0, 190.0)];
        let (from, to) = (p(228.0, 66.0), in_port(&b, 0));
        let all: Vec<Rect> = walls.into_iter().chain([b]).collect();
        let r = route_wire(from, to, &all, &[]);
        assert!(ends(&r, from, to), "{r:?}");
        assert!(r.points.len() >= 2 && r.points.iter().all(|q| q.x.is_finite() && q.y.is_finite()));
        // Same ends on one point: still a path.
        let r = route_wire(from, from, &[], &[]);
        assert!(ends(&r, from, from));
    }

    /// Numbers of an SVG path, in order, and its command letters.
    fn parse(d: &str) -> (Vec<f64>, String) {
        let nums = d
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter(|t| !t.is_empty())
            .map(|t| t.parse().unwrap())
            .collect();
        (nums, d.chars().filter(char::is_ascii_alphabetic).collect())
    }

    #[test]
    fn w05_rounded_corners_pass_every_corner_and_never_break_on_short_pieces() {
        let pts = [p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0), p(200.0, 50.0)];
        let (n, cmds) = parse(&rounded_path(&pts, 8.0));
        assert_eq!(cmds, "MLQLQL");
        // Each Q has the corner as control point and ends no more than 8 from it.
        assert_eq!(&n[0..2], [0.0, 0.0]);
        assert_eq!(&n[4..6], [100.0, 0.0], "first corner");
        assert_eq!(&n[10..12], [100.0, 50.0], "second corner");
        assert_eq!(&n[n.len() - 2..], [200.0, 50.0], "ends on the last point");
        assert_eq!((n[2], n[3]), (92.0, 0.0));
        assert_eq!((n[6], n[7]), (100.0, 8.0));

        // The piece between the corners is 6 long: each takes at most half.
        let short = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 6.0), p(30.0, 6.0)];
        let d = rounded_path(&short, 8.0);
        let (n, _) = parse(&d);
        assert!(!d.contains("NaN") && n.iter().all(|v| v.is_finite()), "{d}");
        assert_eq!((n[6], n[7]), (10.0, 3.0), "{d}");

        // Repeated points make no empty piece; one point is just a move.
        let twice = [
            p(0.0, 0.0),
            p(0.0, 0.0),
            p(50.0, 0.0),
            p(50.0, 0.0),
            p(50.0, 40.0),
        ];
        let (n, cmds) = parse(&rounded_path(&twice, 8.0));
        assert_eq!(cmds, "MLQL");
        assert!(n.iter().all(|v| v.is_finite()));
        assert_eq!(rounded_path(&[p(1.0, 2.0)], 8.0), "M1.0 2.0");
        assert_eq!(rounded_path(&[], 8.0), "");
    }
}
