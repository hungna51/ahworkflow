//! Where everything of a diagram stands: numbers only, so it can be tested without a window.

use std::collections::{BTreeMap, BTreeSet};

use ahw_core::quy_trinh::mo_ta::{self, Doc};
use ahw_core::quy_trinh::so_do::{Dir, IN_WORK, ITEMS, Kind, Link, Step, Store, item_of};

use crate::strings::t;

/// The key of the block that says when a session opens.
pub const OPENS: &str = "mo-phien";
/// The block of the whole picture where the user confirms what is new.
pub const CONFIRMS: &str = "xac-nhan";

/// The key of an item of a store.
pub fn item_key(name: &str) -> String {
    format!("kho:{name}")
}

pub fn item_name(key: &str) -> Option<&str> {
    key.strip_prefix("kho:")
}

/// The colours of `quy_trinh.css`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// One of the four levels of the knowledge store.
    Level(u8),
    Knowledge,
    Data,
    Flow,
    Opens,
    Main,
    Wait,
    Split,
    Idea,
    Note,
}

impl Paint {
    pub fn var(self) -> &'static str {
        match self {
            Self::Level(1) => "var(--kt-c1)",
            Self::Level(2) => "var(--kt-c2)",
            Self::Level(3) => "var(--kt-c3)",
            Self::Level(_) => "var(--kt-c4)",
            Self::Knowledge => "var(--qt-c1)",
            Self::Data => "var(--qt-c3)",
            Self::Flow => "var(--qt-day)",
            Self::Opens => "var(--qt-bd)",
            Self::Main => "var(--qt-ai)",
            Self::Wait => "var(--qt-ng)",
            Self::Split => "var(--qt-tr)",
            Self::Idea => "var(--qt-tim)",
            Self::Note => "var(--text-muted)",
        }
    }

    /// The suffix of its gradients and arrow head.
    pub fn id(self) -> &'static str {
        match self {
            Self::Level(1) => "k1",
            Self::Level(2) => "k2",
            Self::Level(3) => "k3",
            Self::Level(_) => "k4",
            Self::Knowledge => "c1",
            Self::Data => "c3",
            _ => "day",
        }
    }

    pub fn of_store(store: Store) -> Self {
        match store {
            Store::Knowledge => Self::Knowledge,
            Store::Data => Self::Data,
        }
    }

    pub fn of_step(kind: Kind) -> Self {
        match kind {
            Kind::Main => Self::Main,
            Kind::Wait => Self::Wait,
            Kind::Split => Self::Split,
        }
    }

    pub fn of_block(kind: mo_ta::Kind) -> Self {
        match kind {
            mo_ta::Kind::Step => Self::Main,
            mo_ta::Kind::Choice => Self::Opens,
            mo_ta::Kind::Data => Self::Data,
            mo_ta::Kind::Idea => Self::Idea,
            mo_ta::Kind::Note => Self::Note,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub key: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rx: f64,
    pub paint: Paint,
    pub title: String,
    pub line: String,
    /// The third line; with it the card has a rule under its title.
    pub more: Option<String>,
    pub tag: Option<&'static str>,
    pub dashed: bool,
    /// Under the card.
    pub below: Option<&'static str>,
    pub aria: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wire {
    pub id: String,
    pub d: String,
    pub paint: Paint,
    pub dash: Option<&'static str>,
    /// The lit plug at its start, and whether it lies on a level edge.
    pub plug: Option<(f64, f64, bool)>,
    /// The two cards; empty for the arrows between the steps of a skill, which no choice lights.
    pub ends: (String, String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub middle: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub x: f64,
    pub w: f64,
    pub h: f64,
    pub paint: Paint,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picture {
    pub w: f64,
    pub h: f64,
    pub bands: Vec<Band>,
    pub heads: Vec<Words>,
    pub cards: Vec<Card>,
    pub wires: Vec<Wire>,
    pub words: Vec<Words>,
}

impl Picture {
    /// Whether `key` stays bright while `chosen` is chosen.
    pub fn near(&self, chosen: Option<&str>, key: &str) -> bool {
        chosen.is_none_or(|c| {
            c == key
                || (self.wires.iter()).any(|w| {
                    (w.ends.0 == c && w.ends.1 == key) || (w.ends.0 == key && w.ends.1 == c)
                })
        })
    }
}

impl Wire {
    pub fn touches(&self, key: &str) -> bool {
        self.ends.0 == key || self.ends.1 == key
    }
}

/// `text` cut to `most` characters.
pub fn cut(text: &str, most: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let kept: String = text.chars().take(most - 1).collect();
    format!("{}…", kept.trim_end_matches([',', ' ']))
}

/// The first block: when a session opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    pub title: String,
    pub line: String,
    pub more: String,
}

/// One block of the middle column.
struct Row {
    key: String,
    y: f64,
    card: Card,
    links: Vec<Link>,
}

const ITEM_W: f64 = 196.0;
const STEP_W: f64 = 256.0;
const GAP: f64 = 112.0;
const LEFT: f64 = 10.0;
const STEP_X: f64 = LEFT + ITEM_W + GAP;
const RIGHT: f64 = STEP_X + STEP_W + GAP;
const STEP_H: f64 = 78.0;
const STEP_GAP: f64 = 46.0;
const TOP: f64 = 54.0;
const ITEM_H: f64 = 50.0;
const ITEM_STEP: f64 = ITEM_H + 14.0;

fn count(links: &[Link], dir: Dir) -> usize {
    links.iter().filter(|l| l.dir == dir).count()
}

fn counted(links: &[Link]) -> String {
    t("qt.read_write")
        .replace("{r}", &count(links, Dir::Read).to_string())
        .replace("{w}", &count(links, Dir::Write).to_string())
}

fn step_card(key: &str, y: f64, paint: Paint, title: &str) -> Card {
    Card {
        key: key.to_owned(),
        x: STEP_X,
        y,
        w: STEP_W,
        h: STEP_H,
        rx: 11.0,
        paint,
        title: title.to_owned(),
        line: String::new(),
        more: Some(String::new()),
        tag: None,
        dashed: false,
        below: None,
        aria: String::new(),
    }
}

/// The diagram of one process: what it reads and writes on both sides, its steps between.
pub fn process(name: &str, opens: &Opening, steps: &[Step]) -> Picture {
    let mut y = TOP;
    let mut rows = vec![Row {
        key: OPENS.into(),
        y,
        card: Card {
            line: opens.line.clone(),
            more: Some(opens.more.clone()),
            tag: Some(t("qt.tag_opens")),
            aria: format!("{}: {}", t("qt.kind_opens"), opens.title),
            ..step_card(OPENS, y, Paint::Opens, &opens.title)
        },
        links: Vec::new(),
    }];
    for s in steps {
        y += STEP_H + STEP_GAP;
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
        rows.push(Row {
            key: s.id.clone(),
            y,
            card: Card {
                line: s.skills.join(", "),
                more: Some(more),
                tag: Some(tag),
                dashed: s.kind == Kind::Split,
                aria: format!("{kind}: {}", s.title),
                ..step_card(&s.id, y, Paint::of_step(s.kind), &s.title)
            },
            links: s.links.clone(),
        });
    }
    let head = t("qt.column_process").replace("{name}", name);
    let mut p = columns(&rows, &head);
    for (i, row) in rows.iter().enumerate() {
        let Some(next) = rows.get(i + 1) else { break };
        p.wires.push(down(row, next.y));
        if let Some(s) = steps.get(i)
            && !s.when.trim().is_empty()
        {
            p.words.push(Words {
                x: STEP_X + STEP_W / 2.0 + 13.0,
                y: next.y - 18.0,
                text: cut(&s.when, 34),
                middle: false,
            });
        }
    }
    for s in steps {
        let at = |id: &str| rows.iter().find(|r| r.key == id);
        let (Some(from), Some(to)) = (at(&s.id), s.back.as_deref().and_then(at)) else {
            continue;
        };
        let x = STEP_X + 44.0;
        // Next to it: straight up. Farther: along the left side, past the steps between.
        let near = from.y - to.y < (STEP_H + STEP_GAP) * 1.5;
        let d = if near {
            format!("M{x} {}V{}", from.y, to.y + STEP_H + 4.0)
        } else {
            let (y1, y2) = (from.y + 14.0, to.y + STEP_H - 14.0);
            let out = STEP_X - 26.0;
            format!("M{STEP_X} {y1}C{out} {y1} {out} {y2} {} {y2}", STEP_X - 4.0)
        };
        p.wires.push(Wire {
            id: format!("{}<", s.id),
            d,
            paint: Paint::Flow,
            dash: Some("4 4"),
            plug: Some(if near {
                (x, from.y, true)
            } else {
                (STEP_X, from.y + 14.0, false)
            }),
            ends: Default::default(),
        });
        p.words.push(Words {
            x: x + 11.0,
            y: from.y - 18.0,
            text: t("qt.again").to_owned(),
            middle: false,
        });
    }
    p
}

fn down(from: &Row, to: f64) -> Wire {
    let x = STEP_X + STEP_W / 2.0;
    let y = from.y + STEP_H;
    Wire {
        id: format!("{}>", from.key),
        d: format!("M{x} {y}V{}", to - 4.0),
        paint: Paint::Flow,
        dash: None,
        plug: Some((x, y, true)),
        ends: Default::default(),
    }
}

/// One process of the whole picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Whole {
    pub key: String,
    pub name: String,
    pub line: String,
    pub links: Vec<Link>,
    /// An arrow leads from it to the next one.
    pub leads: bool,
}

/// What a process reads and writes, each item once in each direction.
pub fn all_links(steps: &[Step]) -> Vec<Link> {
    let mut seen = BTreeSet::new();
    (steps.iter().flat_map(|s| &s.links))
        .filter(|l| seen.insert((l.item.clone(), l.dir == Dir::Write)))
        .cloned()
        .collect()
}

/// The first page: how what is known goes round between the processes and the two stores.
pub fn whole(all: &[Whole]) -> Picture {
    let mut y = TOP;
    let mut rows = Vec::new();
    for w in all {
        let paint = if w.key == CONFIRMS {
            Paint::Wait
        } else {
            Paint::Main
        };
        rows.push(Row {
            key: w.key.clone(),
            y,
            card: Card {
                line: cut(&w.line, 40),
                more: Some(counted(&w.links)),
                aria: w.name.clone(),
                ..step_card(&w.key, y, paint, &w.name)
            },
            links: w.links.clone(),
        });
        y += STEP_H + STEP_GAP + 26.0;
    }
    let mut p = columns(&rows, t("qt.column_processes"));
    for (i, w) in all.iter().enumerate() {
        if let (true, Some(next)) = (w.leads, rows.get(i + 1)) {
            p.wires.push(down(&rows[i], next.y));
        }
    }
    p
}

/// The rows in the middle, the items they use on both sides, and the wires between.
fn columns(rows: &[Row], head: &str) -> Picture {
    let low = rows.last().map_or(TOP, |r| r.y + STEP_H);
    let mut uses: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for r in rows {
        for l in &r.links {
            uses.entry(l.item.as_str())
                .or_default()
                .push(r.y + STEP_H / 2.0);
        }
    }
    let mut at: BTreeMap<&str, f64> = BTreeMap::new();
    for store in [Store::Knowledge, Store::Data] {
        // Each item beside the steps that use it, none over another, and none far below.
        let mut here: Vec<(&str, f64)> = (ITEMS.iter())
            .filter(|i| i.store == store)
            .filter_map(|i| {
                let ys = uses.get(i.name)?;
                let middle = ys.iter().sum::<f64>() / ys.len() as f64;
                Some((i.name, middle - ITEM_H / 2.0))
            })
            .collect();
        here.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut last = f64::NEG_INFINITY;
        for h in &mut here {
            h.1 = h.1.max(last + ITEM_STEP).max(TOP);
            last = h.1;
        }
        let room = low.max(TOP + here.len() as f64 * ITEM_STEP - 14.0);
        let mut next = room - ITEM_H + ITEM_STEP;
        for h in here.iter_mut().rev() {
            h.1 = h.1.min(next - ITEM_STEP);
            next = h.1;
        }
        at.extend(here);
    }
    let end = at.values().map(|y| y + ITEM_H).fold(low, f64::max);
    let mut p = Picture {
        w: RIGHT + ITEM_W + LEFT,
        h: end + 20.0,
        ..Picture::default()
    };
    for (paint, x, name) in [
        (Paint::Knowledge, LEFT, t("qt.store_knowledge")),
        (Paint::Data, RIGHT, t("qt.store_data")),
    ] {
        p.bands.push(Band {
            x: x - 6.0,
            w: ITEM_W + 12.0,
            h: end + 10.0,
            paint,
        });
        p.heads.push(Words {
            x: x + ITEM_W / 2.0,
            y: 31.0,
            text: name.to_owned(),
            middle: true,
        });
    }
    p.heads.push(Words {
        x: STEP_X + STEP_W / 2.0,
        y: 31.0,
        text: head.to_owned(),
        middle: true,
    });
    for (name, y) in &at {
        let Some(i) = item_of(name) else { continue };
        let store = match i.store {
            Store::Knowledge => t("qt.store_knowledge"),
            Store::Data => t("qt.store_data"),
        };
        p.cards.push(Card {
            key: item_key(name),
            x: if i.store == Store::Knowledge {
                LEFT
            } else {
                RIGHT
            },
            y: *y,
            w: ITEM_W,
            h: ITEM_H,
            rx: 9.0,
            paint: Paint::of_store(i.store),
            title: i.name.to_owned(),
            line: i.at.to_owned(),
            more: None,
            tag: None,
            dashed: i.name == IN_WORK,
            below: None,
            aria: format!("{store}: {}", i.name),
        });
    }
    store_wires(&mut p, rows, &at);
    p.cards.extend(rows.iter().map(|r| r.card.clone()));
    p
}

/// The plugs on each side of a card are spread so that no wire hides another.
fn spread(mut ends: Vec<(usize, f64)>, y: f64, h: f64, out: &mut BTreeMap<usize, f64>) {
    ends.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = ends.len() as f64;
    for (i, (wire, _)) in ends.into_iter().enumerate() {
        out.insert(wire, y + h * (i as f64 + 1.0) / (n + 1.0));
    }
}

fn store_wires(p: &mut Picture, rows: &[Row], at: &BTreeMap<&str, f64>) {
    // (row, link, store of the link)
    let all: Vec<(&Row, &Link, Store)> = (rows.iter())
        .flat_map(|r| r.links.iter().map(move |l| (r, l)))
        .filter_map(|(r, l)| Some((r, l, item_of(&l.item)?.store)))
        .collect();
    let (mut by_step, mut by_item) = (BTreeMap::new(), BTreeMap::new());
    for r in rows {
        for store in [Store::Knowledge, Store::Data] {
            let ends = (all.iter().enumerate())
                .filter(|(_, w)| w.0.key == r.key && w.2 == store)
                .map(|(i, w)| (i, at[w.1.item.as_str()]))
                .collect();
            spread(ends, r.y, STEP_H, &mut by_step);
        }
    }
    for (name, y) in at {
        let ends = (all.iter().enumerate())
            .filter(|(_, w)| w.1.item == *name)
            .map(|(i, w)| (i, w.0.y))
            .collect();
        spread(ends, *y, ITEM_H, &mut by_item);
    }
    for (i, (row, link, store)) in all.iter().enumerate() {
        let (side, item_x, step_x) = match store {
            Store::Knowledge => (1.0, LEFT + ITEM_W, STEP_X),
            Store::Data => (-1.0, RIGHT, STEP_X + STEP_W),
        };
        let reads = link.dir == Dir::Read;
        // The arrow head stops short of the card it points to.
        let item = (item_x + if reads { 0.0 } else { 4.0 * side }, by_item[&i]);
        let step = (step_x - if reads { 4.0 * side } else { 0.0 }, by_step[&i]);
        let (from, to, way) = if reads {
            (item, step, side)
        } else {
            (step, item, -side)
        };
        let bend = GAP * 0.52 * way;
        p.wires.push(Wire {
            id: format!("{}|{i}", row.key),
            d: format!(
                "M{} {}C{} {} {} {} {} {}",
                from.0,
                from.1,
                from.0 + bend,
                from.1,
                to.0 - bend,
                to.1,
                to.0,
                to.1
            ),
            paint: Paint::of_store(*store),
            dash: (!reads).then_some("6 5"),
            plug: Some((from.0, from.1, false)),
            ends: (item_key(&link.item), row.key.clone()),
        });
    }
}

/// A description diagram, as its blocks were laid.
pub fn document(doc: &Doc) -> Picture {
    let (w, h) = doc.size();
    let mut p = Picture {
        w: f64::from(w.max(880)),
        h: f64::from(h.max(400)),
        ..Picture::default()
    };
    for (i, a) in doc.arrows.iter().enumerate() {
        let (Some(from), Some(to)) = (doc.block(&a.from), doc.block(&a.to)) else {
            continue;
        };
        let (d, x, y) = mo_ta::wire(from, to);
        let below = to.y >= from.y + from.height();
        let plug = d
            .strip_prefix('M')
            .and_then(|r| r.split_once('C'))
            .and_then(|(m, _)| m.split_once(' '))
            .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?, below)));
        p.wires.push(Wire {
            id: format!("d{i}"),
            d,
            paint: Paint::Flow,
            // It goes back up.
            dash: (to.y + to.height() <= from.y).then_some("6 4"),
            plug,
            ends: (a.from.clone(), a.to.clone()),
        });
        if !a.words.trim().is_empty() {
            p.words.push(Words {
                x: f64::from(x),
                y: f64::from(y),
                text: cut(&a.words, 34),
                middle: true,
            });
        }
    }
    for b in &doc.blocks {
        p.cards.push(Card {
            key: b.id.clone(),
            x: f64::from(b.x),
            y: f64::from(b.y),
            w: f64::from(mo_ta::WIDTH),
            h: f64::from(b.height()),
            rx: if b.kind == mo_ta::Kind::Choice {
                20.0
            } else {
                9.0
            },
            paint: Paint::of_block(b.kind),
            title: b.title.clone(),
            line: b.note.clone(),
            more: None,
            tag: None,
            dashed: b.kind == mo_ta::Kind::Note,
            below: b.child.is_some().then(|| t("qt.has_child")),
            aria: b.title.clone(),
        });
    }
    p
}

/// One move of "Xem chạy": what lights up, what runs along which wires, and what is said.
#[derive(Debug, Clone, PartialEq)]
pub struct Beat {
    pub words: String,
    pub cards: Vec<String>,
    pub wires: Vec<String>,
    pub ms: u64,
    /// Done after this beat.
    pub done: Vec<String>,
}

/// The show of a process, in the order its session would go.
pub fn show_process(p: &Picture, order: &[(String, String)], waits: &[String]) -> Vec<Beat> {
    let mut beats = Vec::new();
    for (key, title) in order {
        let mine = |reads: bool| -> Vec<&Wire> {
            (p.wires.iter())
                .filter(|w| w.ends.1 == *key && w.dash.is_none() == reads)
                .collect()
        };
        let beat = |words: String, wires: &[&Wire], ms| Beat {
            words,
            cards: (wires.iter().map(|w| w.ends.0.clone()))
                .chain([key.clone()])
                .collect(),
            wires: wires.iter().map(|w| w.id.clone()).collect(),
            ms,
            done: Vec::new(),
        };
        let names = |wires: &[&Wire]| {
            let all: Vec<&str> = (wires.iter())
                .filter_map(|w| item_name(&w.ends.0))
                .collect();
            all.join(", ")
        };
        let reads = mine(true);
        if !reads.is_empty() {
            let words = format!("{title}: {} {}", t("qt.play_reads"), names(&reads));
            beats.push(beat(words, &reads, 750));
        }
        let words = if waits.contains(key) {
            format!("{title}: {}", t("qt.play_waits"))
        } else {
            title.clone()
        };
        beats.push(beat(words, &[], 650));
        let writes = mine(false);
        if !writes.is_empty() {
            let words = format!("{title}: {} {}", t("qt.play_writes"), names(&writes));
            beats.push(beat(words, &writes, 750));
        }
        let next = format!("{key}>");
        beats.push(Beat {
            words: title.clone(),
            cards: Vec::new(),
            wires: (p.wires.iter())
                .filter(|w| w.id == next)
                .map(|w| w.id.clone())
                .collect(),
            ms: 380,
            done: vec![key.clone()],
        });
    }
    beats
}

/// The show of a description diagram: along its arrows from what nothing points to.
pub fn show_document(p: &Picture) -> Vec<Beat> {
    let into: BTreeSet<&str> = p.wires.iter().map(|w| w.ends.1.as_str()).collect();
    let mut row: Vec<&str> = (p.cards.iter())
        .map(|c| c.key.as_str())
        .filter(|k| !into.contains(k) && p.wires.iter().any(|w| w.ends.0 == *k))
        .collect();
    if row.is_empty() {
        // Everything is pointed to: a ring starts at its first block.
        row.extend(p.cards.first().map(|c| c.key.as_str()));
    }
    let mut seen: BTreeSet<&str> = row.iter().copied().collect();
    let mut beats = Vec::new();
    while !row.is_empty() {
        let title =
            |k: &&str| (p.cards.iter().find(|c| c.key == **k)).map_or("", |c| c.title.as_str());
        let words = row.iter().map(title).collect::<Vec<_>>().join(", ");
        let keys: Vec<String> = row.iter().map(|k| (*k).to_owned()).collect();
        let out: Vec<&Wire> = (p.wires.iter())
            .filter(|w| row.contains(&w.ends.0.as_str()))
            .collect();
        beats.push(Beat {
            words: words.clone(),
            cards: keys.clone(),
            wires: Vec::new(),
            ms: 600,
            done: Vec::new(),
        });
        beats.push(Beat {
            words,
            cards: keys.clone(),
            wires: out.iter().map(|w| w.id.clone()).collect(),
            ms: 750,
            done: keys,
        });
        row = (out.iter().map(|w| w.ends.1.as_str()))
            .filter(|k| seen.insert(k))
            .collect();
    }
    beats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(item: &str, dir: Dir) -> Link {
        Link {
            item: item.into(),
            dir,
            what: String::new(),
            missing: String::new(),
        }
    }

    fn step(id: &str, links: Vec<Link>) -> Step {
        Step {
            id: id.into(),
            title: id.to_uppercase(),
            source: "x".into(),
            links,
            ..Step::default()
        }
    }

    fn opens() -> Opening {
        Opening {
            title: "Đơn mới".into(),
            line: String::new(),
            more: String::new(),
        }
    }

    fn sample() -> Vec<Step> {
        let mut last = step(
            "c",
            vec![link("Luật", Dir::Read), link(IN_WORK, Dir::Write)],
        );
        last.back = Some("a".into());
        last.when = "Có tấm bẻ".into();
        vec![
            step(
                "a",
                vec![link("Từ ngữ", Dir::Read), link("Vật liệu", Dir::Read)],
            ),
            step(
                "b",
                vec![link("Từ ngữ", Dir::Read), link("Luật", Dir::Read)],
            ),
            last,
        ]
    }

    #[test]
    fn wf_40_no_card_lies_over_another_and_all_are_inside() {
        let p = process("Làm đơn", &opens(), &sample());
        for (i, a) in p.cards.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= p.w && a.y >= 0.0 && a.y + a.h <= p.h);
            for b in &p.cards[i + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{} over {}", a.key, b.key);
            }
        }
    }

    #[test]
    fn wf_41_a_read_is_whole_and_leads_to_the_step_a_write_is_dashed() {
        let p = process("Làm đơn", &opens(), &sample());
        let stores: Vec<&Wire> = p.wires.iter().filter(|w| !w.ends.0.is_empty()).collect();
        assert_eq!(stores.len(), 6);
        assert_eq!(stores.iter().filter(|w| w.dash.is_some()).count(), 1);
        assert!(stores.iter().all(|w| w.ends.0.starts_with("kho:")));
        // Three arrows down, one back.
        assert_eq!(p.wires.len() - stores.len(), 4);
        assert!(p.words.iter().any(|w| w.text == "Có tấm bẻ"));
    }

    #[test]
    fn wf_42_a_choice_lights_what_it_is_linked_with() {
        let p = process("Làm đơn", &opens(), &sample());
        assert!(p.near(None, "b"));
        assert!(p.near(Some("kho:Từ ngữ"), "a") && p.near(Some("kho:Từ ngữ"), "b"));
        assert!(!p.near(Some("kho:Từ ngữ"), "c"));
        assert!(p.near(Some("c"), "kho:Luật") && !p.near(Some("c"), "kho:Vật liệu"));
    }

    #[test]
    fn wf_43_the_show_goes_through_every_step_once_and_ends() {
        let steps = sample();
        let p = process("Làm đơn", &opens(), &steps);
        let order: Vec<_> = [(OPENS.to_owned(), "Mở".to_owned())]
            .into_iter()
            .chain(steps.iter().map(|s| (s.id.clone(), s.title.clone())))
            .collect();
        let beats = show_process(&p, &order, &["b".into()]);
        let done: Vec<&String> = beats.iter().flat_map(|b| &b.done).collect();
        assert_eq!(done, [OPENS, "a", "b", "c"]);
        assert!(beats.iter().any(|b| b.words.contains(t("qt.play_waits"))));

        let mut doc = Doc::new("d", "Tên", "Nhóm");
        doc.blocks = ["k1", "k2"]
            .map(|id| mo_ta::Block {
                id: id.into(),
                title: id.into(),
                ..mo_ta::Block::default()
            })
            .into();
        // A ring: it must not run for ever.
        doc.arrows = [("k1", "k2"), ("k2", "k1")]
            .map(|(a, b)| mo_ta::Arrow {
                from: a.into(),
                to: b.into(),
                words: String::new(),
            })
            .into();
        doc.arrange();
        assert_eq!(show_document(&document(&doc)).len(), 4);
    }

    #[test]
    fn wf_44_the_whole_picture_names_each_item_once_for_a_process() {
        let links = all_links(&sample());
        assert_eq!(links.len(), 4);
        let one = |key: &str, leads| Whole {
            key: key.into(),
            name: key.into(),
            line: String::new(),
            links: links.clone(),
            leads,
        };
        let p = whole(&[one("a", true), one("b", false), one("c", false)]);
        let flow = p.wires.iter().filter(|w| w.ends.0.is_empty()).count();
        assert_eq!((flow, p.cards.len()), (1, 3 + 4));
    }

    #[test]
    fn wf_45_a_long_name_is_cut_at_whole_letters() {
        assert_eq!(cut("Đọc đơn", 20), "Đọc đơn");
        assert_eq!(cut("Đọc đơn, vẽ", 9), "Đọc đơn…");
    }
}
