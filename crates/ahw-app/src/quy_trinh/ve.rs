//! Draws a [`Picture`]: flat cards, glowing wires, and the packets that run along them.

use std::collections::BTreeSet;
use std::time::Duration;

use dioxus::prelude::*;

use super::hinh::{Beat, Card, Paint, Picture, Wire, cut};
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

fn defs() -> Element {
    rsx! {
        defs {
            for p in PAINTS {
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

fn card(c: &Card) -> Element {
    let color = c.paint.var();
    let (x, y, w, h, rx) = (c.x, c.y, c.w, c.h, c.rx);
    let ruled = c.more.is_some();
    let (line_x, line_y) = if ruled {
        (x + 16.0, y + 51.0)
    } else {
        (x + 29.0, y + 39.0)
    };
    let room = if ruled && c.tag.is_some() { 26 } else { 38 };
    // A card of a store is narrower than a step.
    let title = cut(&c.title, ((w - 40.0) / 7.6) as usize);
    let line = cut(&c.line, room.min(((w - 34.0) / 5.9) as usize));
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
        if ruled {
            line { class: "ke", x1: "{x + 1.0}", x2: "{x + w - 1.0}", y1: "{y + 33.5}", y2: "{y + 33.5}" }
        }
        if !line.is_empty() {
            text { class: "tp", x: "{line_x}", y: "{line_y}", "{line}" }
        }
        if let Some(more) = c.more.as_ref().filter(|m| !m.is_empty()) {
            text { class: "tp", x: "{x + 16.0}", y: "{y + 67.0}", {cut(more, 40)} }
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
) -> Element {
    let mut drag = use_signal(|| None::<Drag>);
    // Picture units for a screen pixel.
    let mut scale = use_signal(|| 1.0f64);
    let mut frame = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut moved = use_signal(|| false);
    let near = |key: &str| picture.near(chosen.as_deref(), key);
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
            style: "min-width:{least}px;max-width:{picture.w * 1.15}px",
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
            {defs()}
            for b in picture.bands.iter() {
                rect {
                    x: "{b.x}",
                    y: "4",
                    width: "{b.w}",
                    height: "{b.h}",
                    rx: "15",
                    style: "fill:color-mix(in srgb,{b.paint.var()} 5%,transparent);stroke:color-mix(in srgb,{b.paint.var()} 20%,transparent)",
                }
            }
            for w in picture.heads.iter() {
                text { class: "tt", x: "{w.x}", y: "{w.y}", text_anchor: "middle", "{w.text}" }
            }
            for w in picture.wires.iter() {
                {
                    let on = chosen.as_deref().is_some_and(|c| w.touches(c));
                    wire(w, chosen.is_some() && !on, on)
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
                    {card(c)}
                }
            }
            for w in picture.words.iter() {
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
        });
    }
}

/// The words and the button over the bottom of a picture.
#[component]
pub fn PlayBar(show: Show, beats: Vec<Beat>) -> Element {
    let lit = show.lit.read();
    let playing = lit.playing;
    rsx! {
        div { class: "qt-play",
            span { role: "status", "{lit.words}" }
            button {
                r#type: "button",
                "data-role": "qt-play",
                onclick: move |_| {
                    if playing {
                        show.stop();
                    } else {
                        show.play(beats.clone());
                    }
                },
                if playing { {t("qt.play_stop")} } else { {t("qt.play")} }
            }
        }
    }
}
