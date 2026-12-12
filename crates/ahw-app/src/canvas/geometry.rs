//! Pure canvas math. Screen position = canvas position * zoom + pan.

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

pub fn clamp_zoom(zoom: f64) -> f64 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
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
        let anchor = self.to_canvas(cursor);
        let zoom = clamp_zoom(self.zoom * factor);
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
}
