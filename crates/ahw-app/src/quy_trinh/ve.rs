//! Draws a [`Picture`]: flat cards, glowing wires, and the packets that run along them.

use std::collections::BTreeSet;
use std::time::Duration;

use dioxus::prelude::*;

use super::hinh::{Beat, Card, Paint, Picture, Wire, Words, cut};
use crate::strings::t;

/// What is lit, by a real session or by "Xem chạy".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lit {
    pub now: BTreeSet<String>,
    pub done: BTreeSet<String>,
    /// The wires a packet runs along, in how many ms; the number is new for each run.
    pub packets: Option<(u64, Vec<String>, u64)>,
    /// What is said under the picture; it goes on while there is a show.
    pub words: String,
    pub playing: bool,
}

const PAINTS: [Paint; 3] = [Paint::Knowledge, Paint::Data, Paint::Flow];
const LEVELS: [Paint; 4] = [
    Paint::Level(1),
    Paint::Level(2),
    Paint::Level(3),
    Paint::Level(4),
];

/// The words of a [`Joint`]; its middle is at `x`, `y`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tag {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub words: String,
    /// A smaller line under the words.
    pub more: String,
    /// It stands in a frame of its own, not on a wire.
    pub framed: bool,
    pub aria: String,
}

impl Tag {
    pub fn tall(&self) -> f64 {
        if self.more.is_empty() { 25.0 } else { 38.0 }
    }
}

/// What can be chosen beside the cards: a wire, or the words on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Joint {
    pub key: String,
    /// The line to press; empty for words alone.
    pub d: String,
    /// Without words it is for the mouse only: the page gives the keyboard another way.
    pub tag: Option<Tag>,
}

fn joint(j: &Joint) -> Element {
    rsx! {
        if !j.d.is_empty() {
            path { class: "bam", d: "{j.d}" }
        }
        if let Some(g) = &j.tag {
            {
                let h = g.tall();
                rsx! {
                    rect { class: if g.framed { "vk khung" } else { "vk" }, x: "{g.x - g.w / 2.0}", y: "{g.y - h / 2.0}", width: "{g.w}", height: "{h}", rx: "6" }
                    text { class: "nh", x: "{g.x}", y: if g.more.is_empty() { "{g.y + 4.5}" } else { "{g.y - 3.0}" }, text_anchor: "middle", "{g.words}" }
                    if !g.more.is_empty() {
                        text { class: "nh phu", x: "{g.x}", y: "{g.y + 13.0}", text_anchor: "middle", "{g.more}" }
                    }
                }
            }
        }
    }
}

fn defs(levels: bool) -> Element {
    rsx! {
        defs {
            for p in PAINTS.into_iter().chain(LEVELS.into_iter().filter(|_| levels)) {
                marker {
                    id: "qt-m-{p.id()}",
                    view_box: "0 0 10 10",
                    ref_x: "8",
                    ref_y: "5",
                    marker_width: "8",
                    marker_height: "8",
                    marker_units: "userSpaceOnUse",
                    orient: "auto",
                    path { d: "M0 .6L9 5L0 9.4L2.4 5z", style: "fill:{p.var()}" }
                }
                radialGradient { id: "qt-s-{p.id()}",
                    stop { offset: "0", stop_color: "var(--qt-loi)" }
                    stop { offset: ".28", stop_color: p.var(), stop_opacity: ".75" }
                    stop { offset: "1", stop_color: p.var(), stop_opacity: "0" }
                }
                linearGradient { id: "qt-t-{p.id()}", x1: "0", y1: "0", x2: "0", y2: "1",
                    stop { offset: "0", stop_color: p.var(), stop_opacity: "0" }
                    stop { offset: ".5", stop_color: "var(--qt-loi)" }
                    stop { offset: "1", stop_color: p.var(), stop_opacity: "0" }
                }
                linearGradient { id: "qt-n-{p.id()}",
                    stop { offset: "0", stop_color: p.var(), stop_opacity: "0" }
                    stop { offset: ".5", stop_color: "var(--qt-loi)" }
                    stop { offset: "1", stop_color: p.var(), stop_opacity: "0" }
                }
            }
        }
    }
}

fn wire(w: &Wire, dim: bool, strong: bool) -> Element {
    let (color, id) = (w.paint.var(), w.paint.id());
    rsx! {
        g {
            key: "{w.id}",
            class: if strong { "day manh" } else { "day" },
            opacity: if dim { ".13" } else { "1" },
            "data-l": "{w.id}",
            path { class: "h1", d: "{w.d}", stroke: color }
            path { class: "h2", d: "{w.d}", stroke: color }
            path {
                class: "m1",
                d: "{w.d}",
                stroke: color,
                stroke_dasharray: w.dash.unwrap_or("none"),
                marker_end: "url(#qt-m-{id})",
            }
            if w.dash.is_none() {
                path { class: "l1", d: "{w.d}", stroke: "var(--qt-loi)" }
            }
            if let Some((x, y, level)) = w.plug {
                g { class: "cam",
                    if level {
                        rect { x: "{x - 17.0}", y: "{y - 0.7}", width: "34", height: "1.4", fill: "url(#qt-n-{id})" }
                    } else {
                        rect { x: "{x - 0.7}", y: "{y - 15.0}", width: "1.4", height: "30", fill: "url(#qt-t-{id})" }
                    }
                    circle { cx: "{x}", cy: "{y}", r: "7", fill: "url(#qt-s-{id})" }
                    circle { cx: "{x}", cy: "{y}", r: "1.7", fill: "var(--qt-loi)" }
                }
            }
        }
    }
}

/// A card; `last` is its last line, `done` whether its number has a tick.
fn card(c: &Card, last: Option<&Words>, done: bool) -> Element {
    let color = c.paint.var();
    let (x, y, w, h, rx) = (c.x, c.y, c.w, c.h, c.rx);
    let ruled = c.more.is_some();
    let (line_x, line_y) = if ruled {
        (x + 16.0, y + 51.0)
    } else {
        (x + 29.0, y + 39.0)
    };
    // As much as stands beside the tag, or the number, on a card this wide.
    let wide = ((w - 34.0) / 5.9) as usize;
    let room = match c.tag {
        Some(tag) if ruled => 26.min(wide.saturating_sub(tag.chars().count() + 1)),
        _ => 38.min(wide),
    };
    let side = if c.no.is_some() { 54.0 } else { 40.0 };
    let title = cut(&c.title, ((w - side) / 7.2) as usize);
    let line = cut(&c.line, room);
    rsx! {
        rect { class: "vs v3", x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{rx}", stroke: color }
        rect { class: "vs v2", x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{rx}", stroke: color }
        rect { class: "n", x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{rx}" }
        rect { class: "vs v1", x: "{x + 0.5}", y: "{y + 0.5}", width: "{w - 1.0}", height: "{h - 1.0}", rx: "{rx}", stroke: color }
        if c.dashed {
            rect {
                x: "{x + 0.5}",
                y: "{y + 0.5}",
                width: "{w - 1.0}",
                height: "{h - 1.0}",
                rx: "{rx}",
                fill: "none",
                stroke: color,
                stroke_width: "1",
                stroke_dasharray: "5 5",
                opacity: ".7",
            }
        }
        circle { class: "qd", cx: "{x + 16.0}", cy: "{y + 17.0}", r: "8", fill: color }
        circle { cx: "{x + 16.0}", cy: "{y + 17.0}", r: "3.4", fill: color }
        text { class: "tt", x: "{x + 29.0}", y: "{y + 22.0}", "{title}" }
        if let Some(no) = c.no {
            text { class: "tp", x: "{x + w - 12.0}", y: "{y + 22.0}", text_anchor: "end",
                if done { "✓ {no}" } else { "{no}" }
            }
        }
        if ruled {
            line { class: "ke", x1: "{x + 1.0}", x2: "{x + w - 1.0}", y1: "{y + 33.5}", y2: "{y + 33.5}" }
        }
        if !line.is_empty() {
            text { class: "tp", x: "{line_x}", y: "{line_y}", "{line}" }
        }
        if let Some(more) = c.more.as_ref().filter(|m| !m.is_empty()) {
            text { class: "tp", x: "{x + 16.0}", y: "{y + 67.0}", {cut(more, 40.min(wide))} }
        }
        if let Some(w) = last {
            text { class: "tp kh", x: "{w.x}", y: "{w.y}", {t("qt.card_when")} " {w.text}" }
        }
        if let Some(tag) = c.tag {
            text { class: "tp ph", x: "{x + w - 14.0}", y: "{y + 51.0}", text_anchor: "end", "{tag}" }
        }
        if let Some(below) = c.below {
            text { class: "td", x: "{x + w - 12.0}", y: "{y + h + 15.0}", text_anchor: "end", "{below}" }
        }
    }
}

/// A card being moved: which, where the pointer went down, and how far it is.
#[derive(Debug, Clone, PartialEq)]
struct Drag {
    key: String,
    from: (f64, f64),
    by: (f64, f64),
}

/// Below this many screen pixels a press is a click.
const SLACK: f64 = 6.0;

#[component]
pub fn Drawing(
    picture: Picture,
    label: String,
    chosen: Option<String>,
    lit: Lit,
    /// The least width it is drawn at; the box scrolls below that.
    #[props(default = 700)]
    least: u32,
    on_pick: EventHandler<Option<String>>,
    /// A card was moved by that much; with it the cards can be moved.
    on_move: Option<EventHandler<(String, f64, f64)>>,
    #[props(default)] joints: Vec<Joint>,
    /// The cards, wires and joints that stay bright; without it, what touches the chosen card.
    #[props(default)]
    glow: Option<BTreeSet<String>>,
    /// Drawn at this many screen pixels for a unit, in a frame that scrolls.
    #[props(default)]
    zoom: Option<f64>,
) -> Element {
    let mut drag = use_signal(|| None::<Drag>);
    // Picture units for a screen pixel.
    let mut scale = use_signal(|| 1.0f64);
    let mut frame = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut moved = use_signal(|| false);
    let near = |key: &str| match &glow {
        Some(all) => all.contains(key),
        None => picture.near(chosen.as_deref(), key),
    };
    let levels = (picture.cards.iter()).any(|c| matches!(c.paint, Paint::Level(_)));
    let pick = {
        let chosen = chosen.clone();
        move |key: &str| {
            on_pick.call((chosen.as_deref() != Some(key)).then(|| key.to_owned()));
        }
    };
    let movable = on_move.is_some();
    let width = picture.w;
    let packets = lit.packets.clone();
    rsx! {
        svg {
            class: "qt-sd",
            view_box: "0 0 {picture.w} {picture.h}",
            style: match zoom {
                Some(z) => format!("width:{}px;max-width:none", picture.w * z),
                None => format!("min-width:{least}px;max-width:{}px", picture.w * 1.15),
            },
            role: "group",
            "aria-label": "{label}",
            onmounted: move |e| frame.set(Some(e.data())),
            onpointermove: move |e| {
                if let Some(d) = drag.write().as_mut() {
                    let at = e.client_coordinates();
                    d.by = (at.x - d.from.0, at.y - d.from.1);
                    if d.by.0.abs() + d.by.1.abs() > SLACK {
                        moved.set(true);
                    }
                }
            },
            onpointerup: move |_| {
                let Some(d) = drag.take() else { return };
                if let (true, Some(h)) = (moved(), on_move) {
                    h.call((d.key, d.by.0 * scale(), d.by.1 * scale()));
                }
            },
            onpointerleave: move |_| {
                drag.set(None);
                moved.set(false);
            },
            {defs(levels)}
            for b in picture.bands.iter() {
                rect {
                    x: "{b.x}",
                    y: "{b.y}",
                    width: "{b.w}",
                    height: "{b.h}",
                    rx: "15",
                    style: "fill:color-mix(in srgb,{b.paint.var()} 5%,transparent);stroke:color-mix(in srgb,{b.paint.var()} 20%,transparent)",
                }
            }
            for w in picture.heads.iter() {
                text { class: "tt", x: "{w.x}", y: "{w.y}", text_anchor: if w.middle { "middle" } else { "start" }, "{w.text}" }
            }
            for w in picture.wires.iter() {
                {
                    let on = match &glow {
                        Some(all) => all.contains(&w.id),
                        None => chosen.as_deref().is_some_and(|c| w.touches(c)),
                    };
                    wire(w, (chosen.is_some() || glow.is_some()) && !on, on)
                }
            }
            for j in joints.iter() {
                g {
                    key: "{j.key}",
                    class: "mu",
                    "data-k": "{j.key}",
                    role: j.tag.as_ref().map(|_| "button"),
                    tabindex: j.tag.as_ref().map(|_| "0"),
                    "aria-label": j.tag.as_ref().map(|g| g.aria.clone()),
                    "aria-pressed": j.tag.as_ref().map(|_| (chosen.as_deref() == Some(j.key.as_str())).to_string()),
                    opacity: if near(&j.key) { "1" } else { ".3" },
                    onclick: {
                        let (key, pick) = (j.key.clone(), pick.clone());
                        move |_| pick(&key)
                    },
                    onkeydown: {
                        let (key, pick) = (j.key.clone(), pick.clone());
                        move |e: KeyboardEvent| {
                            if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                                e.prevent_default();
                                pick(&key);
                            }
                        }
                    },
                    {joint(j)}
                }
            }
            for c in picture.cards.iter() {
                g {
                    key: "{c.key}",
                    class: format!(
                        "k{}{}{}",
                        if movable { " keo" } else { "" },
                        if lit.now.contains(&c.key) { " dang" } else { "" },
                        if lit.done.contains(&c.key) { " xong" } else { "" },
                    ),
                    tabindex: "0",
                    role: "button",
                    "aria-pressed": if chosen.as_deref() == Some(c.key.as_str()) { "true" } else { "false" },
                    "aria-label": "{c.aria}",
                    "data-k": "{c.key}",
                    opacity: if near(&c.key) { "1" } else { ".38" },
                    transform: match drag.read().as_ref() {
                        Some(d) if d.key == c.key && moved() => {
                            format!("translate({} {})", d.by.0 * scale(), d.by.1 * scale())
                        }
                        _ => String::from("translate(0 0)"),
                    },
                    onpointerdown: {
                        let key = c.key.clone();
                        move |e: PointerEvent| {
                            moved.set(false);
                            if !movable {
                                return;
                            }
                            let at = e.client_coordinates();
                            drag.set(Some(Drag { key: key.clone(), from: (at.x, at.y), by: (0.0, 0.0) }));
                            let Some(f) = frame() else { return };
                            spawn(async move {
                                if let Ok(r) = f.get_client_rect().await
                                    && r.width() > 0.0
                                {
                                    scale.set(width / r.width());
                                }
                            });
                        }
                    },
                    onclick: {
                        let (key, pick) = (c.key.clone(), pick.clone());
                        move |_| {
                            // The end of a move is not a click.
                            if !moved() {
                                pick(&key);
                            }
                            moved.set(false);
                        }
                    },
                    onkeydown: {
                        let (key, pick) = (c.key.clone(), pick.clone());
                        move |e: KeyboardEvent| {
                            if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                                e.prevent_default();
                                pick(&key);
                            }
                        }
                    },
                    {
                        let last = picture.words.iter().find(|w| w.card.as_ref() == Some(&c.key));
                        card(c, last, lit.done.contains(&c.key))
                    }
                }
            }
            for w in picture.words.iter().filter(|w| w.card.is_none()) {
                text {
                    class: "nh",
                    x: "{w.x}",
                    y: "{w.y}",
                    text_anchor: if w.middle { "middle" } else { "start" },
                    "{w.text}"
                }
            }
            if let Some((run, wires, ms)) = packets {
                g { key: "{run}", class: "goi", "aria-hidden": "true",
                    for w in picture.wires.iter().filter(|w| wires.contains(&w.id)) {
                        for (class, color) in [("g1", w.paint.var()), ("g2", w.paint.var()), ("g3", "var(--qt-loi)")] {
                            path {
                                class,
                                d: "{w.d}",
                                stroke: color,
                                path_length: "100",
                                style: "animation-duration:{ms}ms",
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The show: it only lights the picture up, nothing is run.
#[derive(Clone, Copy, PartialEq)]
pub struct Show {
    pub lit: Signal<Lit>,
    run: Signal<u64>,
}

pub fn use_show() -> Show {
    Show {
        lit: use_signal(Lit::default),
        run: use_signal(|| 0),
    }
}

impl Show {
    pub fn stop(mut self) {
        self.run.with_mut(|r| *r += 1);
        self.lit.set(Lit::default());
    }

    /// A packet once along the wires of what was chosen, to see which way they go.
    pub fn once(mut self, wires: Vec<String>) {
        self.stop();
        let run = *self.run.peek();
        self.lit.write().packets = Some((run, wires, 900));
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(900)).await;
            if *self.run.peek() == run {
                self.lit.write().packets = None;
            }
        });
    }

    pub fn play(mut self, beats: Vec<Beat>) {
        self.stop();
        let run = *self.run.peek();
        self.lit.write().playing = true;
        spawn(async move {
            for b in beats {
                {
                    // Each run of a packet starts anew.
                    let mut lit = self.lit.write();
                    let n = lit.packets.as_ref().map_or(0, |p| p.0) + 1;
                    lit.words = b.words;
                    lit.now = b.cards.into_iter().collect();
                    lit.packets = Some((n, b.wires, b.ms));
                }
                tokio::time::sleep(Duration::from_millis(b.ms)).await;
                if *self.run.peek() != run {
                    return;
                }
                self.lit.write().done.extend(b.done);
            }
            self.lit.set(Lit {
                words: t("qt.play_end").to_owned(),
                ..Lit::default()
            });
            // Long enough to read; then what stood there comes back.
            tokio::time::sleep(Duration::from_secs(4)).await;
            if *self.run.peek() == run {
                self.lit.set(Lit::default());
            }
        });
    }
}

/// The button that starts and stops the show.
#[component]
pub fn PlayButton(show: Show, beats: Vec<Beat>, on_start: Option<EventHandler<()>>) -> Element {
    let playing = show.lit.read().playing;
    rsx! {
        button {
            r#type: "button",
            "data-role": "qt-play",
            onclick: move |_| {
                if playing {
                    show.stop();
                } else {
                    if let Some(h) = on_start {
                        h.call(());
                    }
                    show.play(beats.clone());
                }
            },
            if playing { {t("qt.play_stop")} } else { {t("qt.play")} }
        }
    }
}

/// The words and the button over the bottom of a picture.
#[component]
pub fn PlayBar(show: Show, beats: Vec<Beat>) -> Element {
    rsx! {
        div { class: "qt-play",
            span { role: "status", "{show.lit.read().words}" }
            PlayButton { show, beats }
        }
    }
}
