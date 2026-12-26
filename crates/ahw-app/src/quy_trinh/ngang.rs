//! The diagram of one process, laid out for a wide screen (spec 11a, 11j, 11k): the knowledge
//! store above, the data store below, the steps between them in rows that go to and fro.

use std::collections::BTreeMap;

use ahw_core::quy_trinh::so_do::{Dir, Kind, Link, Step, Store, item_of};

use super::hinh::{Band, Card, Opening, Paint, Picture, Wire, Words, counted, cut, item_key};
use super::hinh::{ITEM_H, OPENS, STEP_H};
use crate::strings::t;

const ITEM_W: f64 = 186.0;
const STEP_W: f64 = 214.0;
/// A step with a condition has one line more, and all are as tall as the tallest.
const TALL_H: f64 = 94.0;
const GAP: f64 = 44.0;
const ROW_GAP: f64 = 60.0;
/// Between a band and the steps.
const BETWEEN: f64 = 46.0;
const EDGE: f64 = 28.0;
const ITEM_GAP: f64 = 22.0;
const ITEM_ROW: f64 = ITEM_H + 14.0;
const BAND_H: f64 = ITEM_H + 16.0;
/// The name of a store stands left of its items.
const NAME_W: f64 = 124.0;
/// Wires in the same gap run beside each other.
const LANE: f64 = 7.0;

/// It is drawn no larger than this.
const LARGEST: f64 = 1.1;
/// As small as this it reads well: more rows would not help.
const GOOD: f64 = 0.85;
/// Smaller than this it is not squeezed into the height: the page scrolls down.
const LEAST: f64 = 0.72;
/// Smaller than this nothing can be read: the box scrolls sideways.
const FLOOR: f64 = 0.6;

/// How the cards are arranged.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    cols: usize,
    rows: usize,
    /// Rows of items in the band above.
    item_rows: usize,
    card_h: f64,
    gap: f64,
    w: f64,
    h: f64,
}

impl Frame {
    fn new(n: usize, cols: usize, item_rows: usize, card_h: f64, items: (usize, usize)) -> Self {
        let rows = n.div_ceil(cols);
        let c = cols as f64;
        let widest = items.0.div_ceil(item_rows).max(items.1) as f64;
        let w = (2.0 * EDGE + c * STEP_W + (c - 1.0) * GAP)
            .max(NAME_W + 12.0 + widest * (ITEM_W + ITEM_GAP) - ITEM_GAP);
        let mut f = Self {
            cols,
            rows,
            item_rows,
            card_h,
            gap: if cols > 1 {
                (w - 2.0 * EDGE - c * STEP_W) / (c - 1.0)
            } else {
                0.0
            },
            w,
            h: 0.0,
        };
        f.h = f.data_y() + BAND_H + 4.0;
        f
    }

    /// The fewest rows that still read well, else the way that reads best. Whether it fits the
    /// height too; when no way does, the best for the width alone.
    fn choose(n: usize, card_h: f64, items: (usize, usize), room: (f64, f64)) -> (Self, bool) {
        let all: Vec<Self> = (n.min(2)..=n.clamp(1, 7))
            .flat_map(|c| (1..=3).map(move |r| Self::new(n, c.max(1), r, card_h, items)))
            .collect();
        let whole = |f: &Self| (room.0 / f.w).min(room.1 / f.h).min(LARGEST);
        let good = (all.iter().filter(|f| whole(f) >= GOOD)).min_by(|a, b| {
            let lines = |f: &Self| f.rows + f.item_rows;
            (lines(a).cmp(&lines(b))).then(whole(b).total_cmp(&whole(a)))
        });
        let f = good.copied().unwrap_or_else(|| {
            (all.iter().skip(1)).fold(
                all[0],
                |a, f| if whole(f) > whole(&a) + 0.01 { *f } else { a },
            )
        });
        if whole(&f) >= LEAST {
            return (f, true);
        }
        // The page scrolls down: as short as it can be while the width still reads well.
        let wide = |f: &Self| (room.0 / f.w).min(GOOD);
        let f = (all.into_iter())
            .max_by(|a, b| (wide(a).total_cmp(&wide(b))).then(b.h.total_cmp(&a.h)))
            .unwrap_or(f);
        (f, false)
    }

    fn band_h(&self) -> f64 {
        self.item_rows as f64 * ITEM_ROW + 2.0
    }

    fn row_y(&self, row: usize) -> f64 {
        4.0 + self.band_h() + BETWEEN + row as f64 * (self.card_h + ROW_GAP)
    }

    fn col_x(&self, col: usize) -> f64 {
        EDGE + col as f64 * (STEP_W + self.gap)
    }

    fn data_y(&self) -> f64 {
        self.row_y(self.rows - 1) + self.card_h + BETWEEN
    }

    /// The place of the card with this number: every second row runs back.
    fn place(&self, i: usize) -> (usize, usize) {
        let (row, c) = (i / self.cols, i % self.cols);
        (row, if row % 2 == 1 { self.cols - 1 - c } else { c })
    }
}

/// One block of the middle.
struct Block<'a> {
    key: &'a str,
    row: usize,
    col: usize,
    x: f64,
    y: f64,
    links: &'a [Link],
}

/// An item of a store and its place.
struct Item {
    store: Store,
    row: usize,
    x: f64,
    y: f64,
}

/// A row of cards a wire has to pass, and where it can: the middle of each gap and how far the
/// wires may lie from it.
#[derive(Clone)]
struct Pass {
    top: f64,
    low: f64,
    at: Vec<(f64, f64)>,
}

type Point = (f64, f64);

/// A line down or up, bent only between the rows.
struct Path {
    start: Point,
    /// Two handles and an end; without handles it is straight.
    parts: Vec<(Option<(Point, Point)>, Point)>,
}

impl Path {
    /// From `a` to `b` through the gaps nearest to `near`; `lanes` counts the wires in a gap.
    fn through(
        a: Point,
        b: Point,
        passes: &[&Pass],
        near: f64,
        lanes: &mut BTreeMap<(i64, i64), u32>,
    ) -> Self {
        let way = if b.1 >= a.1 { 1.0 } else { -1.0 };
        let mut parts = Vec::new();
        let (mut x, mut y) = a;
        for p in passes {
            let (gap, wide) = (p.at.iter().copied())
                .min_by(|m, n| (m.0 - near).abs().total_cmp(&(n.0 - near).abs()))
                .unwrap_or((near, 0.0));
            let n = lanes.entry((p.top as i64, gap as i64)).or_default();
            *n += 1;
            let side = if *n % 2 == 1 { -1.0 } else { 1.0 };
            let gx = gap + side * (f64::from(*n / 2) * LANE).min(wide);
            let (enter, leave) = if way > 0.0 {
                (p.top, p.low)
            } else {
                (p.low, p.top)
            };
            let k = ((enter - y).abs() * 0.55).max(16.0) * way;
            parts.push((Some(((x, y + k), (gx, enter - k))), (gx, enter)));
            parts.push((None, (gx, leave)));
            (x, y) = (gx, leave);
        }
        let k = ((b.1 - y).abs() * 0.55).max(18.0) * way;
        parts.push((Some(((x, y + k), (b.0, b.1 - k))), b));
        Self { start: a, parts }
    }

    /// The same line drawn from its other end.
    fn back(self) -> Self {
        let mut parts = Vec::with_capacity(self.parts.len());
        let mut from = self.start;
        for (handles, to) in self.parts {
            parts.push((handles.map(|(a, b)| (b, a)), from));
            from = to;
        }
        parts.reverse();
        Self { start: from, parts }
    }

    fn d(&self) -> String {
        let p = |p: Point| format!("{:.1} {:.1}", p.0, p.1);
        let mut d = format!("M{}", p(self.start));
        for (handles, to) in &self.parts {
            match handles {
                Some((a, b)) => d += &format!("C{} {} {}", p(*a), p(*b), p(*to)),
                None => d += &format!("V{:.1}", to.1),
            }
        }
        d
    }
}

/// Spreads plugs along an edge in the order of where they lead; `turn` keeps the middle free for
/// the arrow to the next row.
fn spread(mut ends: Vec<(usize, f64)>, x: f64, w: f64, turn: bool, out: &mut BTreeMap<usize, f64>) {
    ends.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = ends.len() as f64;
    for (i, (wire, _)) in ends.into_iter().enumerate() {
        let mut at = (i as f64 + 1.0) / (n + 1.0);
        if turn && (at - 0.5).abs() < 0.12 {
            at = if i % 2 == 1 { 0.7 } else { 0.3 };
        }
        out.insert(wire, x + w * at);
    }
}

/// The items the steps use, each near the steps that use it and none over another.
fn items<'a>(f: &Frame, blocks: &[Block<'a>]) -> BTreeMap<&'a str, Item> {
    let mut uses: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for b in blocks {
        for l in b.links {
            uses.entry(l.item.as_str())
                .or_default()
                .push(b.x + STEP_W / 2.0);
        }
    }
    let mut at = BTreeMap::new();
    for store in [Store::Knowledge, Store::Data] {
        let mut here: Vec<(&str, f64)> = (uses.iter())
            .filter(|(name, _)| item_of(name).is_some_and(|i| i.store == store))
            .map(|(name, xs)| {
                let middle = xs.iter().sum::<f64>() / xs.len() as f64;
                (*name, middle - ITEM_W / 2.0)
            })
            .collect();
        here.sort_by(|a, b| a.1.total_cmp(&b.1));
        let rows = if store == Store::Knowledge {
            f.item_rows
        } else {
            1
        };
        for row in 0..rows {
            let mut line: Vec<(&str, f64)> = here.iter().skip(row).step_by(rows).copied().collect();
            let mut last = f64::NEG_INFINITY;
            for i in &mut line {
                i.1 = i.1.max(last + ITEM_W + ITEM_GAP).max(NAME_W);
                last = i.1;
            }
            let mut next = f.w - 12.0 + ITEM_GAP;
            for i in line.iter_mut().rev() {
                i.1 = i.1.min(next - ITEM_W - ITEM_GAP);
                next = i.1;
            }
            let y = match store {
                Store::Knowledge => 12.0 + row as f64 * ITEM_ROW,
                Store::Data => f.data_y() + 8.0,
            };
            at.extend(line.into_iter().map(|(name, x)| {
                let item = Item { store, row, x, y };
                (name, item)
            }));
        }
    }
    at
}

/// Where a wire can pass each row of steps: between two, outside, or over an empty place.
fn step_passes(f: &Frame, blocks: &[Block]) -> Vec<Pass> {
    (0..f.rows)
        .map(|row| {
            let out = EDGE / 2.0;
            let mut at = vec![(out, out - 4.0), (f.w - out, out - 4.0)];
            let half = f.gap / 2.0;
            at.extend((1..f.cols).map(|c| (f.col_x(c) - half, half - 4.0)));
            let taken = |c: usize| blocks.iter().any(|b| (b.row, b.col) == (row, c));
            at.extend(
                (0..f.cols)
                    .filter(|c| !taken(*c))
                    .map(|c| (f.col_x(c) + STEP_W / 2.0, STEP_W / 2.0)),
            );
            Pass {
                top: f.row_y(row) - 9.0,
                low: f.row_y(row) + f.card_h + 9.0,
                at,
            }
        })
        .collect()
}

/// The same for the rows of items above.
fn item_passes(f: &Frame, at: &BTreeMap<&str, Item>) -> Vec<Pass> {
    (0..f.item_rows)
        .map(|row| {
            let here = (at.values()).filter(|i| i.store == Store::Knowledge && i.row == row);
            let mut xs: Vec<f64> = here.map(|i| i.x).collect();
            xs.sort_by(f64::total_cmp);
            let last = xs.last().map(|x| x + ITEM_W + ITEM_GAP / 2.0);
            let y = 12.0 + row as f64 * ITEM_ROW;
            Pass {
                top: y - 4.0,
                low: y + ITEM_H + 4.0,
                at: (xs.iter().map(|x| x - ITEM_GAP / 2.0).chain(last))
                    .map(|x| (x, ITEM_GAP / 2.0 - 3.0))
                    .collect(),
            }
        })
        .collect()
}

fn store_wires(p: &mut Picture, f: &Frame, blocks: &[Block], at: &BTreeMap<&str, Item>) {
    let all: Vec<(usize, usize, &Link, &Item)> = (blocks.iter().enumerate())
        .flat_map(|(b, block)| (block.links.iter().enumerate()).map(move |(i, l)| (b, i, l)))
        .filter_map(|(b, i, l)| Some((b, i, l, at.get(l.item.as_str())?)))
        .collect();
    let turns = |b: usize| blocks.get(b + 1).is_some_and(|n| n.row != blocks[b].row);
    let (mut by_step, mut by_item) = (BTreeMap::new(), BTreeMap::new());
    for (b, block) in blocks.iter().enumerate() {
        for store in [Store::Knowledge, Store::Data] {
            let ends = (all.iter().enumerate())
                .filter(|(_, w)| w.0 == b && w.3.store == store)
                .map(|(i, w)| (i, w.3.x))
                .collect();
            let turn = match store {
                Store::Data => turns(b),
                Store::Knowledge => b > 0 && turns(b - 1),
            };
            spread(ends, block.x, STEP_W, turn, &mut by_step);
        }
    }
    for (name, item) in at {
        let ends = (all.iter().enumerate())
            .filter(|(_, w)| w.2.item == *name)
            .map(|(i, w)| (i, blocks[w.0].x))
            .collect();
        spread(ends, item.x, ITEM_W, false, &mut by_item);
    }
    let (steps, above) = (step_passes(f, blocks), item_passes(f, at));
    let mut lanes = BTreeMap::new();
    for (n, (b, i, link, item)) in all.iter().enumerate() {
        let (block, reads) = (&blocks[*b], link.dir == Dir::Read);
        let (step_x, item_x) = (by_step[&n], by_item[&n]);
        // The arrow head stops short of the card it points to.
        let (short_step, short_item) = if reads { (4.0, 0.0) } else { (0.0, 4.0) };
        let path = match item.store {
            Store::Knowledge => {
                let from = (item_x, item.y + ITEM_H + short_item);
                let to = (step_x, block.y - short_step);
                let mut passes: Vec<&Pass> = (above[item.row + 1..].iter())
                    .chain(&steps[..block.row])
                    .collect();
                if reads {
                    Path::through(from, to, &passes, step_x, &mut lanes)
                } else {
                    passes.reverse();
                    Path::through(to, from, &passes, step_x, &mut lanes)
                }
            }
            Store::Data => {
                let from = (item_x, item.y - short_item);
                let to = (step_x, block.y + f.card_h + short_step);
                let passes: Vec<&Pass> = steps[block.row + 1..].iter().rev().collect();
                let up = Path::through(from, to, &passes, item_x, &mut lanes);
                if reads { up } else { up.back() }
            }
        };
        p.wires.push(Wire {
            id: format!("{}|{i}", block.key),
            d: path.d(),
            paint: Paint::of_store(item.store),
            dash: (!reads).then_some("6 5"),
            plug: Some((path.start.0, path.start.1, true)),
            ends: (item_key(&link.item), block.key.to_owned()),
        });
    }
}

/// An arrow of the steps themselves; no choice lights it.
fn flow(id: String, d: String, plug: (f64, f64, bool), dash: Option<&'static str>) -> Wire {
    Wire {
        id,
        d,
        paint: Paint::Flow,
        dash,
        plug: Some(plug),
        ends: Default::default(),
    }
}

/// The arrow from a step to the next one.
fn on(f: &Frame, a: &Block, b: &Block) -> Wire {
    let id = format!("{}>", a.key);
    if a.row == b.row {
        let y = a.y + 17.0;
        let (from, to) = if b.col > a.col {
            (a.x + STEP_W, b.x - 4.0)
        } else {
            (a.x, b.x + STEP_W + 4.0)
        };
        return flow(id, format!("M{from} {y}H{to}"), (from, y, false), None);
    }
    let (x, y) = (a.x + STEP_W / 2.0, a.y + f.card_h);
    flow(id, format!("M{x} {y}V{}", b.y - 4.0), (x, y, true), None)
}

/// The arrow back to an earlier step, the `nth` that leads there, and the middle of its words.
fn again(f: &Frame, a: &Block, b: &Block, nth: usize) -> (Wire, Point) {
    let id = format!("{}<", a.key);
    let right = b.x > a.x;
    let (d, from, words) = if a.row == b.row {
        // Under the row.
        let (x1, y) = (a.x + STEP_W / 2.0, a.y + f.card_h);
        let shift = nth as f64 * 24.0;
        let x2 = b.x
            + if right {
                STEP_W * 0.32 - shift
            } else {
                STEP_W * 0.68 + shift
            };
        let deep = 30.0 + nth as f64 * 14.0;
        let d = format!(
            "M{x1} {y}C{x1} {} {x2} {} {x2} {}",
            y + deep,
            y + deep,
            y + 4.0
        );
        (d, (x1, y), ((x1 + x2) / 2.0, y + deep * 0.75 + 5.0))
    } else if a.col == b.col {
        let x = a.x + STEP_W * 0.72;
        let d = format!("M{x} {}V{}", a.y, b.y + f.card_h + 4.0);
        (d, (x, a.y), (x + 31.0, a.y - ROW_GAP / 2.0 + 5.0))
    } else {
        let (x1, y1) = (a.x + STEP_W * 0.62, a.y);
        let (x2, y2) = (
            b.x + STEP_W * if right { 0.24 } else { 0.76 },
            b.y + f.card_h + 4.0,
        );
        let d = format!("M{x1} {y1}C{x1} {} {x2} {} {x2} {y2}", y1 - 38.0, y2 + 38.0);
        (d, (x1, y1), ((x1 + x2) / 2.0, (y1 + y2) / 2.0 + 5.0))
    };
    (flow(id, d, (from.0, from.1, true), Some("4 4")), words)
}

fn card(b: &Block, h: f64, paint: Paint, title: &str) -> Card {
    Card {
        key: b.key.to_owned(),
        x: b.x,
        y: b.y,
        w: STEP_W,
        h,
        rx: 11.0,
        paint,
        title: title.to_owned(),
        line: String::new(),
        more: None,
        tag: None,
        dashed: false,
        below: None,
        no: None,
        aria: String::new(),
    }
}

/// How many screen pixels a unit of `p` takes in a box of this size.
pub fn zoom(p: &Picture, room: (f64, f64)) -> f64 {
    let wide = (room.0 / p.w).min(LARGEST);
    let z = if p.long { wide } else { wide.min(room.1 / p.h) };
    z.max(FLOOR)
}

/// The diagram of one process for a box of `room` screen pixels.
pub fn process(opens: &Opening, steps: &[Step], room: (f64, f64)) -> Picture {
    let card_h = if steps.iter().any(|s| !s.when.trim().is_empty()) {
        TALL_H
    } else {
        STEP_H
    };
    let used = |store: Store| {
        let all = steps.iter().flat_map(|s| &s.links);
        all.map(|l| l.item.as_str())
            .filter(|i| item_of(i).is_some_and(|i| i.store == store))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    let count = (used(Store::Knowledge), used(Store::Data));
    let (f, fits) = Frame::choose(steps.len() + 1, card_h, count, room);
    let block = |i: usize, key, links| {
        let (row, col) = f.place(i);
        Block {
            key,
            row,
            col,
            x: f.col_x(col),
            y: f.row_y(row),
            links,
        }
    };
    let mut blocks = vec![block(0, OPENS, &[][..])];
    blocks.extend((steps.iter().enumerate()).map(|(i, s)| block(i + 1, &s.id, &s.links)));

    let mut p = Picture {
        w: f.w,
        h: f.h,
        long: !fits,
        ..Picture::default()
    };
    for (paint, y, h, words) in [
        (Paint::Knowledge, 4.0, f.band_h(), t("qt.store_knowledge")),
        (Paint::Data, f.data_y(), BAND_H, t("qt.store_data")),
    ] {
        p.bands.push(Band {
            x: 4.0,
            y,
            w: f.w - 8.0,
            h,
            paint,
        });
        p.heads.push(Words {
            x: 18.0,
            y: y + h / 2.0 + 5.0,
            text: words.to_owned(),
            ..Words::default()
        });
    }
    let at = items(&f, &blocks);
    for (name, i) in &at {
        let Some(known) = item_of(name) else { continue };
        p.cards.push(Card::item(known, i.x, i.y, ITEM_W));
    }
    store_wires(&mut p, &f, &blocks, &at);

    p.cards.push(Card {
        line: opens.line.clone(),
        more: Some(opens.more.clone()),
        tag: Some(t("qt.tag_opens")),
        aria: format!("{}: {}", t("qt.kind_opens"), opens.title),
        ..card(&blocks[0], card_h, Paint::Opens, &opens.title)
    });
    for (i, (s, b)) in steps.iter().zip(&blocks[1..]).enumerate() {
        let (tag, kind) = match s.kind {
            Kind::Main => (t("qt.tag_main"), t("qt.kind_main")),
            Kind::Wait => (t("qt.tag_wait"), t("qt.kind_wait")),
            Kind::Split => (t("qt.tag_split"), t("qt.kind_split")),
        };
        let mut more = counted(&s.links);
        if s.source.is_empty() {
            more = t("qt.unclear_short").to_owned();
        } else if s.doc.is_some() {
            more = format!("{more}. {}", t("qt.has_doc"));
        }
        let no = i + 1;
        p.cards.push(Card {
            line: s.skills.join(", "),
            more: Some(more),
            tag: Some(tag),
            dashed: s.kind == Kind::Split,
            no: Some(no),
            aria: format!(
                "{} {}: {}",
                t("qt.step_n").replace("{n}", &no.to_string()),
                kind,
                s.title
            ),
            ..card(b, card_h, Paint::of_step(s.kind), &s.title)
        });
        if !s.when.trim().is_empty() {
            p.words.push(Words {
                x: b.x + 16.0,
                y: b.y + 85.0,
                text: cut(&s.when, 26),
                card: Some(s.id.clone()),
                ..Words::default()
            });
        }
    }
    for w in blocks.windows(2) {
        p.wires.push(on(&f, &w[0], &w[1]));
    }
    // Several steps may lead back to the same one: the words stand once.
    let mut led: BTreeMap<&str, (usize, Point)> = BTreeMap::new();
    for (s, b) in steps.iter().zip(&blocks[1..]) {
        let Some(to) = (s.back.as_deref()).and_then(|id| blocks.iter().find(|x| x.key == id))
        else {
            continue;
        };
        let nth = led.get(to.key).map_or(0, |l| l.0);
        let (wire, words) = again(&f, b, to, nth);
        p.wires.push(wire);
        led.insert(to.key, (nth + 1, words));
    }
    p.words.extend(led.into_values().map(|(_, (x, y))| Words {
        x,
        y,
        text: t("qt.again").to_owned(),
        middle: true,
        card: None,
    }));
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nine steps that use the stores much, as the process of an order does.
    fn steps(n: usize) -> Vec<Step> {
        let read = |item: &str| Link {
            item: item.into(),
            dir: Dir::Read,
            what: String::new(),
            missing: String::new(),
        };
        let write = |item: &str| Link {
            dir: Dir::Write,
            ..read(item)
        };
        (0..n)
            .map(|i| Step {
                id: format!("b{i}"),
                title: format!("Bước số {i}"),
                source: "x".into(),
                when: if i == 1 {
                    "Có tấm bẻ".into()
                } else {
                    String::new()
                },
                back: (i == 5 || i == 6).then(|| "b3".to_owned()),
                links: match i % 3 {
                    0 => vec![read("Từ ngữ"), read("Vật liệu"), write("Đơn đang làm")],
                    1 => vec![read("Luật"), write("Chờ xác nhận")],
                    _ => vec![read("Đơn hoàn thành"), read("Đơn đang làm")],
                },
                ..Step::default()
            })
            .collect()
    }

    fn drawn(n: usize, room: (f64, f64)) -> Picture {
        let opens = Opening {
            title: "Đơn mới".into(),
            line: String::new(),
            more: String::new(),
        };
        process(&opens, &steps(n), room)
    }

    const ROOMS: [(f64, f64); 4] = [
        (1190.0, 640.0),
        (1500.0, 760.0),
        (900.0, 500.0),
        (330.0, 560.0),
    ];

    #[test]
    fn wf_100_a_process_of_nine_steps_fits_a_common_window_and_can_be_read() {
        for room in [(1120.0, 640.0), (1190.0, 660.0), (1500.0, 760.0)] {
            let p = drawn(9, room);
            let z = zoom(&p, room);
            assert!(!p.long && z >= LEAST, "{room:?}: {z}");
            assert!(
                p.w * z <= room.0 + 0.5 && p.h * z <= room.1 + 0.5,
                "{room:?}"
            );
        }
        // A small box: as wide as the box, and longer than it.
        let small = (700.0, 300.0);
        let p = drawn(9, small);
        assert!(p.long && p.h * zoom(&p, small) > small.1);
        assert!(p.w * zoom(&p, small) <= small.0 + 0.5);
    }

    #[test]
    fn wf_101_no_card_lies_over_another_whatever_the_box() {
        for n in [1, 2, 5, 9, 14] {
            for room in ROOMS {
                let p = drawn(n, room);
                for (i, a) in p.cards.iter().enumerate() {
                    assert!(a.x >= 0.0 && a.x + a.w <= p.w && a.y >= 0.0 && a.y + a.h <= p.h);
                    for b in &p.cards[i + 1..] {
                        let apart = a.x + a.w <= b.x
                            || b.x + b.w <= a.x
                            || a.y + a.h <= b.y
                            || b.y + b.h <= a.y;
                        assert!(apart, "{n} {room:?}: {} over {}", a.key, b.key);
                    }
                }
            }
        }
    }

    /// The points a wire goes through.
    fn along(d: &str) -> Vec<Point> {
        let mut out: Vec<Point> = Vec::new();
        for part in d
            .split_inclusive(|c: char| c.is_ascii_alphabetic())
            .collect::<Vec<_>>()
            .windows(2)
        {
            let kind = part[0].chars().last().unwrap();
            let ns: Vec<f64> = (part[1].trim_end_matches(|c: char| c.is_ascii_alphabetic()))
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            let (x, y) = out.last().copied().unwrap_or_default();
            let mix = |a: f64, b: f64, c: f64, d: f64, t: f64| {
                let s = 1.0 - t;
                a * s * s * s + 3.0 * b * s * s * t + 3.0 * c * s * t * t + d * t * t * t
            };
            let ts = (1..=20).map(|i| f64::from(i) / 20.0);
            match kind {
                'M' => out.push((ns[0], ns[1])),
                'V' => out.extend(ts.map(|t| (x, y + (ns[0] - y) * t))),
                'H' => out.extend(ts.map(|t| (x + (ns[0] - x) * t, y))),
                _ => out.extend(ts.map(|t| {
                    (
                        mix(x, ns[0], ns[2], ns[4], t),
                        mix(y, ns[1], ns[3], ns[5], t),
                    )
                })),
            }
        }
        out
    }

    #[test]
    fn wf_102_no_wire_runs_over_a_card() {
        for n in [2, 5, 9, 14] {
            for room in ROOMS {
                let p = drawn(n, room);
                for w in &p.wires {
                    for (x, y) in along(&w.d) {
                        let over = p.cards.iter().find(|c| {
                            x > c.x + 1.0
                                && x < c.x + c.w - 1.0
                                && y > c.y + 1.0
                                && y < c.y + c.h - 1.0
                        });
                        assert!(
                            over.is_none(),
                            "{n} {room:?}: {} over {}",
                            w.id,
                            over.unwrap().key
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn wf_103_steps_are_numbered_and_the_way_back_is_said_once() {
        let p = drawn(9, ROOMS[0]);
        let nos: Vec<usize> = p.cards.iter().filter_map(|c| c.no).collect();
        assert_eq!(nos, (1..=9).collect::<Vec<_>>());
        assert_eq!(
            p.words.iter().filter(|w| w.text == t("qt.again")).count(),
            1
        );
        assert_eq!(p.wires.iter().filter(|w| w.id.ends_with('<')).count(), 2);
        let when = p.words.iter().find(|w| w.card.is_some()).unwrap();
        assert_eq!(
            (when.card.as_deref(), when.text.as_str()),
            (Some("b1"), "Có tấm bẻ")
        );
    }
}
