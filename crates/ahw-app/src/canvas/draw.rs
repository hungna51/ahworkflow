//! SVG drawing of one workflow: grid, wires, blocks and ports, plus pan, zoom and fit (G2 V20).
//!
//! Everything is placed in screen space (`position * zoom + pan`), so the markup itself says
//! where each block is.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ahw_core::catalog;
use ahw_core::command::{Command, CommandError, Editor};
use ahw_core::context::Context;
use ahw_core::engine::{BlockState, ParkedJob, parked_in};
use ahw_core::model::{Block, ModelError, Port, Position, Wire, Workflow};
use ahw_core::settings::{self, SettingsStore, View as SavedView};
use ahw_core::snapshot::{self, BlockStatus};
use ahw_core::types::PortTypes;
use dioxus::html::InteractionLocation;
use dioxus::prelude::*;
use serde_json::Value;

use super::geometry::{
    BLOCK_WIDTH, CORNER, GRID, Point, Rect, Route, Segment, Side, View, ZOOM_STEP, block_size,
    port_position, rounded_path, route_wire, snap, tidy, wire_curve, zoom_percent,
};
use crate::bell::{Focus, focus_for};
use crate::inspector::{Inspector, Selected, save_width};
use crate::palette::{AddDrawer, Dragging, Group, drop_command};
use crate::run::{Chip, PaneHost, block_chip, switch_block, waiting_text};
use crate::state::{UiState, close_on_escape};
use crate::strings::{kind_label, t, type_label};

/// Free space kept around the blocks when fitting the view.
const FIT_MARGIN: f64 = 40.0;
/// Wheel zoom: one 100px notch multiplies the zoom by this.
const WHEEL_STEP: f64 = 1.1;

/// One colour per port type: the five built-in types are fixed, a plugin type gets a stable
/// colour made from its name.
pub fn port_color(ty: &str) -> String {
    match ty {
        "text" => "#38bdf8".to_owned(),
        "json" => "#fbbf24".to_owned(),
        "file" => "#a78bfa".to_owned(),
        "image" => "#f472b6".to_owned(),
        "folder" => "#34d399".to_owned(),
        _ => {
            // FNV-1a, so the colour never changes between runs or versions of Rust.
            let h = ty.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
            format!(
                "hsl({} {}% {}%)",
                h % 360,
                60 + (h / 360) % 3 * 10,
                50 + (h / 1080) % 3 * 8
            )
        }
    }
}

/// The block's own title, or its type's label when it has none.
fn display_name(b: &Block) -> String {
    if b.title.is_empty() {
        kind_label(&b.kind)
    } else {
        b.title.clone()
    }
}

fn ellipsize(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        s.chars().take(max - 1).chain(['…']).collect()
    }
}

/// `s` cut to what fits in `width` px of `font_size` text.
/// shortcut: assumes an average letter of 0.6 em; measure the text if wide scripts get cut too early.
fn fit(s: &str, width: f64, font_size: f64) -> String {
    ellipsize(s, ((width / (font_size * 0.6)) as usize).max(1))
}

fn origin(b: &Block) -> Point {
    Point::new(b.position.x, b.position.y)
}

/// Where the port `<block>.<port>` sits in canvas coordinates; `None` for a dangling endpoint.
fn endpoint(wf: &Workflow, end: &str, side: Side) -> Option<Point> {
    let (block, port) = end.split_once('.')?;
    let b = wf.blocks.iter().find(|b| b.id == block)?;
    let ports = match side {
        Side::Input => &b.inputs,
        Side::Output => &b.outputs,
    };
    let i = ports.iter().position(|p| p.name == port)?;
    Some(port_position(origin(b), side, i))
}

/// Canvas points of the output and input port a wire joins.
fn wire_ends(wf: &Workflow, w: &Wire) -> Option<(Point, Point)> {
    Some((
        endpoint(wf, &w.from, Side::Output)?,
        endpoint(wf, &w.to, Side::Input)?,
    ))
}

/// SVG path of the curve the temporary wire follows from a port to the pointer, in screen space.
fn curve_d(from: Point, to: Point, view: View) -> String {
    let c = wire_curve(from, to);
    let [a, b, c2, d] = [c.start, c.c1, c.c2, c.end].map(|p| view.to_screen(p));
    format!(
        "M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
        a.x, a.y, b.x, b.y, c2.x, c2.y, d.x, d.y
    )
}

/// Colours a wire can be given (V23-05), with their label key; `""` is the default colour.
pub const WIRE_COLORS: [(&str, &str); 6] = [
    ("", "wire.color_default"),
    ("#3b82f6", "accent.blue"),
    ("#14b8a6", "accent.teal"),
    ("#f59e0b", "wire.color_amber"),
    ("#ef4444", "wire.color_red"),
    ("#a855f7", "accent.purple"),
];

/// The colours the wires without a colour of their own take in turn (the prototype's `FLOW_COLORS`).
pub const FLOW_COLORS: [&str; 8] = [
    "#7aaaff", "#5eead4", "#fbbf24", "#c084fc", "#fb7185", "#67e8f9", "#a3e635", "#f472b6",
];

/// A wire being drawn from an output port (V23). `line.id` is the `<block>.<port>` it starts
/// at and `line.start` that port; `to` is the input port the pointer was released on.
#[derive(Clone, Debug, PartialEq)]
struct WireDrag {
    line: BlockDrag,
    /// Type of the output port, to dim the input ports it cannot feed.
    ty: String,
    to: Option<String>,
}

/// Ends a wire drag: a release on an input port connects to it, anywhere else cancels.
fn wire_drop(drag: &mut Option<WireDrag>) -> Option<Command> {
    let d = drag.take()?;
    Some(Command::Connect {
        from: d.line.id,
        to: d.to?,
    })
}

/// The wire drag of the open canvas.
#[derive(Clone, Copy)]
struct Wiring(Signal<Option<WireDrag>>);

/// Arrow-key move of a block (V24-02), and with Shift.
const NUDGE: f64 = 10.0;
const NUDGE_FAR: f64 = 50.0;

/// Ids of the blocks in reading order (V24-01): rows top to bottom, each row left to right.
/// A block joins the row above when it starts above the middle of that row's first block.
fn reading_order(wf: &Workflow) -> Vec<String> {
    let mut by_y: Vec<&Block> = wf.blocks.iter().collect();
    by_y.sort_by(|a, b| a.position.y.total_cmp(&b.position.y));
    let mut rows: Vec<Vec<&Block>> = Vec::new();
    let mut row_end = f64::NEG_INFINITY;
    for b in by_y {
        match rows.last_mut() {
            Some(row) if b.position.y < row_end => row.push(b),
            _ => {
                row_end = b.position.y + block_size(b.inputs.len(), b.outputs.len()).1 / 2.0;
                rows.push(vec![b]);
            }
        }
    }
    rows.into_iter()
        .flat_map(|mut row| {
            row.sort_by(|a, b| a.position.x.total_cmp(&b.position.x));
            row
        })
        .map(|b| b.id.clone())
        .collect()
}

/// The block `Tab` (or `Shift + Tab` when `back`) selects after `current`. `None` past either
/// end, so the focus can leave the canvas.
fn tab_block(wf: &Workflow, current: Option<&str>, back: bool) -> Option<String> {
    let order = reading_order(wf);
    let at = current.and_then(|c| order.iter().position(|id| id == c));
    let next = match (at, back) {
        (None, false) => Some(0),
        (None, true) => order.len().checked_sub(1),
        (Some(i), false) => Some(i + 1),
        (Some(i), true) => i.checked_sub(1),
    };
    next.and_then(|i| order.get(i).cloned())
}

/// The move one arrow key gives block `id`: 10px, 50px with Shift (V24-02).
fn nudge(wf: &Workflow, id: &str, key: &Key, far: bool) -> Option<Command> {
    let step = if far { NUDGE_FAR } else { NUDGE };
    let (dx, dy) = match key {
        Key::ArrowLeft => (-step, 0.0),
        Key::ArrowRight => (step, 0.0),
        Key::ArrowUp => (0.0, -step),
        Key::ArrowDown => (0.0, step),
        _ => return None,
    };
    let b = wf.blocks.iter().find(|b| b.id == id)?;
    Some(Command::MoveBlock {
        id: id.to_owned(),
        position: Position {
            x: b.position.x + dx,
            y: b.position.y + dy,
        },
    })
}

/// What `Delete` removes: the chosen wire, else the selected block, with the command the
/// wire's delete button and the Inspector's delete button send (V24-04).
fn delete_command(block: Option<String>, wire: Option<(String, String)>) -> Option<Command> {
    match (wire, block) {
        (Some((from, to)), _) => Some(Command::Disconnect { from, to }),
        (None, Some(id)) => Some(Command::RemoveBlock { id }),
        (None, None) => None,
    }
}

/// A wire made with the keyboard (V24-03): first an output port of the selected block, then
/// one of the input ports its type can feed.
#[derive(Clone, Debug, PartialEq)]
enum KeyWire {
    From {
        block: String,
        at: usize,
    },
    To {
        from: String,
        ty: String,
        /// Valid inputs as `<block>.<port>`, blocks in reading order.
        targets: Vec<String>,
        at: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum WireKey {
    Enter,
    Next,
    Prev,
    Cancel,
}

/// `Enter`, `Esc`, and the arrows or `Tab` that step through the ports.
fn wire_key(key: &Key, back: bool) -> Option<WireKey> {
    Some(match key {
        Key::Enter => WireKey::Enter,
        // Delete while wiring only cancels: the block the wire starts from must outlive the wiring.
        Key::Escape | Key::Delete => WireKey::Cancel,
        Key::Tab if back => WireKey::Prev,
        Key::Tab | Key::ArrowRight | Key::ArrowDown => WireKey::Next,
        Key::ArrowLeft | Key::ArrowUp => WireKey::Prev,
        _ => return None,
    })
}

/// Steps keyboard wiring. `Enter` on the selected block picks among its outputs, `Enter` on an
/// output picks among the valid inputs, `Enter` there connects; `Esc` drops it with no command.
fn key_wire(
    wf: &Workflow,
    state: &mut Option<KeyWire>,
    selected: Option<&str>,
    key: WireKey,
) -> Option<Command> {
    let step = |at: usize, len: usize| match key {
        _ if len == 0 => 0,
        WireKey::Prev => (at + len - 1) % len,
        _ => (at + 1) % len,
    };
    let find = |id: &str| wf.blocks.iter().find(|b| b.id == id);
    match (state.take(), key) {
        (_, WireKey::Cancel) | (None, WireKey::Next | WireKey::Prev) => None,
        (None, WireKey::Enter) => {
            let b = find(selected?)?;
            if !b.outputs.is_empty() {
                *state = Some(KeyWire::From {
                    block: b.id.clone(),
                    at: 0,
                });
            }
            None
        }
        (Some(KeyWire::From { block, at }), WireKey::Enter) => {
            let out = find(&block)?.outputs.get(at)?;
            let types = PortTypes::default();
            let targets = reading_order(wf)
                .iter()
                .filter(|id| **id != block)
                .filter_map(|id| find(id))
                .flat_map(|b| {
                    b.inputs
                        .iter()
                        .filter(|i| types.can_connect(&out.port_type, &i.port_type))
                        .map(move |i| format!("{}.{}", b.id, i.name))
                })
                .collect();
            *state = Some(KeyWire::To {
                from: format!("{block}.{}", out.name),
                ty: out.port_type.clone(),
                targets,
                at: 0,
            });
            None
        }
        (Some(KeyWire::From { block, at }), _) => {
            let len = find(&block).map_or(0, |b| b.outputs.len());
            *state = Some(KeyWire::From {
                at: step(at, len),
                block,
            });
            None
        }
        (
            Some(KeyWire::To {
                from, targets, at, ..
            }),
            WireKey::Enter,
        ) => Some(Command::Connect {
            from,
            to: targets.get(at)?.clone(),
        }),
        (
            Some(KeyWire::To {
                from,
                ty,
                targets,
                at,
            }),
            _,
        ) => {
            *state = Some(KeyWire::To {
                at: step(at, targets.len()),
                from,
                ty,
                targets,
            });
            None
        }
    }
}

/// The keyboard wiring of the open canvas.
#[derive(Clone, Copy)]
struct KeyWiring(Signal<Option<KeyWire>>);

/// The wire selected on the canvas, as `(from, to)`.
#[derive(Clone, Copy)]
struct ChosenWire(Signal<Option<(String, String)>>);

fn block_rects(wf: &Workflow) -> Vec<Rect> {
    wf.blocks
        .iter()
        .map(|b| {
            let (w, h) = block_size(b.inputs.len(), b.outputs.len());
            Rect {
                x: b.position.x,
                y: b.position.y,
                w,
                h,
            }
        })
        .collect()
}

/// How far the arrow and number in the middle of a wire reach from its path, in canvas px.
const WIRE_PAD: f64 = 14.0;

/// The wires of `wf` as drawn, numbered from 0 in workflow order. They are routed in turn: each
/// keeps off the lanes the ones before it took.
fn wire_routes<'a>(wf: &'a Workflow, blocks: &[Rect]) -> Vec<(usize, &'a Wire, Route)> {
    let mut taken: Vec<Segment> = Vec::new();
    wf.wires
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            let (from, to) = wire_ends(wf, w)?;
            let route = route_wire(from, to, blocks, &taken);
            taken.extend(route.lanes());
            Some((i, w, route))
        })
        .collect()
}

/// What "Vừa khung" has to bring into view: every block and every wire with its number, not
/// only the blocks, or a wire that goes round the outside is cut off at the frame's edge.
fn fit_rects(wf: &Workflow) -> Vec<Rect> {
    let blocks = block_rects(wf);
    let wires: Vec<Rect> = wire_routes(wf, &blocks)
        .into_iter()
        .map(|(_, _, route)| {
            let (mut left, mut top) = (route.mid.x, route.mid.y);
            let (mut right, mut bottom) = (left, top);
            for p in &route.points {
                (left, right) = (left.min(p.x), right.max(p.x));
                (top, bottom) = (top.min(p.y), bottom.max(p.y));
            }
            Rect {
                x: left - WIRE_PAD,
                y: top - WIRE_PAD,
                w: right - left + 2.0 * WIRE_PAD,
                h: bottom - top + 2.0 * WIRE_PAD,
            }
        })
        .collect();
    [blocks, wires].concat()
}

/// Grid lines every `GRID` canvas pixels; at low zoom only every fifth line so it stays readable.
fn grid_layer(view: View) -> Element {
    let mut step = GRID * view.zoom;
    if step < 6.0 {
        step *= 5.0;
    }
    rsx! {
        defs {
            pattern {
                id: "ahw-grid",
                width: "{step:.2}",
                height: "{step:.2}",
                x: "{view.pan.x:.2}",
                y: "{view.pan.y:.2}",
                pattern_units: "userSpaceOnUse",
                path {
                    d: "M{step:.2} 0H0V{step:.2}",
                    fill: "none",
                    stroke_width: "1",
                    style: "stroke:var(--grid-line)",
                }
            }
        }
        rect {
            "data-role": "grid",
            width: "100%",
            height: "100%",
            fill: "url(#ahw-grid)",
            style: "pointer-events:none",
        }
    }
}

/// Whether the block a wire starts at is switched on (a block with no recorded state counts as on).
fn source_runs(w: &Wire) -> bool {
    let block = w.from.split_once('.').map_or(w.from.as_str(), |(b, _)| b);
    try_consume_context::<BlockStates>().is_none_or(|s| {
        s.0.read()
            .iter()
            .find(|x| x.id == block)
            .is_none_or(|x| x.state == BlockState::Running)
    })
}

/// Wire number `index` (from 0) along `route`: a square-cornered line in its own colour, with a
/// triangle and its number in the middle. One from a switched-off block is dashed and faint.
fn wire_mark(w: &Wire, index: usize, route: &Route, view: View) -> Element {
    let points: Vec<Point> = route.points.iter().map(|&p| view.to_screen(p)).collect();
    let d = rounded_path(&points, CORNER * view.zoom);
    let hit: Vec<String> = points
        .iter()
        .map(|p| format!("{:.1},{:.1}", p.x, p.y))
        .collect();
    let stroke = if w.color.is_empty() {
        FLOW_COLORS[index % FLOW_COLORS.len()]
    } else {
        w.color.as_str()
    };
    let running = source_runs(w);
    let opacity = if running { "1" } else { "0.35" };
    let mid = view.to_screen(route.mid);
    let name = w.name();
    let chosen_wire = try_consume_context::<ChosenWire>().map(|c| c.0);
    let select = try_consume_context::<Selected>().map(|s| s.0);
    let ends = (w.from.clone(), w.to.clone());
    let chosen = chosen_wire.is_some_and(|c| c.read().as_ref() == Some(&ends));
    rsx! {
        g { key: "{name}",
            path {
                d,
                fill: "none",
                stroke_width: if chosen { "4" } else { "2" },
                stroke_dasharray: if !running { "5 5" },
                opacity,
                style: "stroke:{stroke}",
                role: "img",
                "aria-label": "{t(\"wire.label\")} {name}",
                "data-role": "wire",
                "data-wire": "{name}",
                "data-selected": "{chosen}",
            }
            // Wider invisible stroke, so a 2px wire is easy to press.
            polyline {
                points: hit.join(" "),
                fill: "none",
                stroke_width: "12",
                style: "stroke:transparent;cursor:pointer",
                "aria-hidden": "true",
                "data-role": "wire-hit",
                onpointerdown: move |e: PointerEvent| {
                    e.stop_propagation();
                    if let Some(mut c) = chosen_wire {
                        c.set(Some(ends.clone()));
                    }
                    if let Some(mut s) = select {
                        s.set(None);
                    }
                },
            }
            // The mark in the middle points the way the data flows; the press goes through it.
            polygon {
                points: "-7,-10 14,0 -7,10",
                transform: "translate({mid.x:.1} {mid.y:.1}) rotate({route.angle:.1}) scale({view.zoom:.3})",
                fill: "var(--surface)",
                stroke_width: "1.5",
                stroke_linejoin: "round",
                opacity,
                style: "stroke:{stroke};pointer-events:none",
                "aria-hidden": "true",
                "data-role": "wire-arrow",
            }
            text {
                x: "{mid.x:.1}",
                y: "{mid.y:.1}",
                text_anchor: "middle",
                dominant_baseline: "central",
                font_size: "{9.0 * view.zoom:.2}",
                font_family: "ui-monospace, Consolas, monospace",
                font_weight: "700",
                opacity,
                style: "fill:var(--text);pointer-events:none",
                "aria-hidden": "true",
                "data-role": "wire-number",
                "{index + 1}"
            }
        }
    }
}

/// Width of a port mark: an input is a square of this size, an output a circle of this diameter.
const PORT_SIZE: f64 = 14.0;
/// A port is the card's colour at rest and takes its type colour (`--port`) under the pointer. The
/// `fill` attribute holds the type colour too, for where the style sheet is missing.
const PORT_CLASS: &str = "[fill:var(--surface)] hover:[fill:var(--port)]";

/// One port of a block at `origin`. With `movable`, a press on an output port starts a wire
/// and a release on an input port ends it there; while a wire is drawn, the input ports its
/// type cannot feed are dimmed (V23-02).
fn port_mark(block: &str, origin: Point, p: &Port, side: Side, i: usize, movable: bool) -> Element {
    let at = port_position(Point::new(0.0, 0.0), side, i);
    let (anchor, dx, name) = match side {
        Side::Input => ("start", 12.0, "in"),
        Side::Output => ("end", -12.0, "out"),
    };
    let wiring = try_consume_context::<Wiring>()
        .map(|w| w.0)
        .filter(|_| movable);
    let end = format!("{block}.{}", p.name);
    let keyed = try_consume_context::<KeyWiring>()
        .filter(|_| movable)
        .and_then(|k| k.0.read().clone());
    let valid = match (
        side,
        &keyed,
        wiring.and_then(|w| w.read().as_ref().map(|d| d.ty.clone())),
    ) {
        (Side::Input, Some(KeyWire::To { targets, .. }), _) => targets.contains(&end),
        (Side::Input, _, Some(ty)) => PortTypes::default().can_connect(&ty, &p.port_type),
        _ => true,
    };
    // The port keyboard wiring points at (V24-03).
    let focus = match (side, &keyed) {
        (Side::Output, Some(KeyWire::From { block: b, at })) => b == block && *at == i,
        (Side::Input, Some(KeyWire::To { targets, at, .. })) => targets.get(*at) == Some(&end),
        _ => false,
    };
    let start = port_position(origin, side, i);
    let ty = p.port_type.clone();
    let color = port_color(&p.port_type);
    rsx! {
        g { key: "{name}{p.name}", "aria-hidden": "true",
            opacity: if !valid { "0.3" },
            style: if wiring.is_some() && side == Side::Output { "cursor:crosshair" },
            onpointerdown: move |e: PointerEvent| {
                if let (Side::Output, Some(mut w)) = (side, wiring) {
                    // The press starts a wire, not a block drag.
                    e.stop_propagation();
                    let c = e.client_coordinates();
                    w.set(Some(WireDrag {
                        line: BlockDrag::new(end.clone(), start, Point::new(c.x, c.y)),
                        ty: ty.clone(),
                        to: None,
                    }));
                }
            },
            onpointerup: {
                let end = format!("{block}.{}", p.name);
                move |_: PointerEvent| {
                    if let (Side::Input, Some(mut w)) = (side, wiring)
                        && let Some(d) = w.write().as_mut()
                    {
                        d.to = Some(end.clone());
                    }
                }
            },
            if focus {
                circle {
                    cx: "{at.x}",
                    cy: "{at.y}",
                    r: "11",
                    fill: "none",
                    stroke_width: "2",
                    style: "stroke:var(--accent-c)",
                    "data-role": "port-focus",
                }
            }
            if side == Side::Input {
                rect {
                    x: "{at.x - PORT_SIZE / 2.0}",
                    y: "{at.y - PORT_SIZE / 2.0}",
                    width: "{PORT_SIZE}",
                    height: "{PORT_SIZE}",
                    rx: "3",
                    class: PORT_CLASS,
                    fill: "{color}",
                    stroke_width: "2",
                    style: "--port:{color};stroke:{color}",
                    "data-role": "port",
                    "data-port": "{block}.{p.name}",
                    "data-side": name,
                    "data-port-type": "{p.port_type}",
                    "data-valid": "{valid}",
                }
            } else {
                circle {
                    cx: "{at.x}",
                    cy: "{at.y}",
                    r: "{PORT_SIZE / 2.0}",
                    class: PORT_CLASS,
                    fill: "{color}",
                    stroke_width: "2",
                    style: "--port:{color};stroke:{color}",
                    "data-role": "port",
                    "data-port": "{block}.{p.name}",
                    "data-side": name,
                    "data-port-type": "{p.port_type}",
                    "data-valid": "{valid}",
                }
            }
            text {
                x: "{at.x + dx}",
                y: "{at.y}",
                text_anchor: anchor,
                dominant_baseline: "central",
                font_size: "10.5",
                style: if side == Side::Output { "fill:var(--accent-c)" } else { "fill:var(--text-muted)" },
                "data-role": "port-label",
                {fit(&p.name, BLOCK_WIDTH / 2.0 - 14.0, 11.0)}
            }
        }
    }
}

/// A block being dragged (V22): it follows the pointer divided by the zoom and lands on the grid.
#[derive(Clone, Debug, PartialEq)]
struct BlockDrag {
    id: String,
    /// The block's canvas position when the drag began.
    start: Point,
    /// Pointer (client px) when the drag began, and now.
    grab: Point,
    now: Point,
}

impl BlockDrag {
    fn new(id: String, start: Point, grab: Point) -> Self {
        Self {
            id,
            start,
            grab,
            now: grab,
        }
    }

    /// Where the block is drawn while dragging: not yet on the grid.
    fn position(&self, zoom: f64) -> Point {
        Point::new(
            self.start.x + (self.now.x - self.grab.x) / zoom,
            self.start.y + (self.now.y - self.grab.y) / zoom,
        )
    }
}

/// What the pointer or keyboard does to a block drag.
enum DragInput {
    To(Point),
    Release,
    Cancel,
}

/// Steps a block drag. Only a release that moves the block gives a command, so one drag
/// writes one `MoveBlock`; a cancel (`Esc`) leaves the block where it was.
fn drag_step(drag: &mut Option<BlockDrag>, input: DragInput, zoom: f64) -> Option<Command> {
    match input {
        DragInput::To(p) => {
            if let Some(d) = drag {
                d.now = p;
            }
            None
        }
        DragInput::Cancel => {
            *drag = None;
            None
        }
        DragInput::Release => {
            let d = drag.take()?;
            let p = d.position(zoom);
            let at = Position {
                x: snap(p.x),
                y: snap(p.y),
            };
            (d.now != d.grab && (at.x, at.y) != (d.start.x, d.start.y)).then_some(
                Command::MoveBlock {
                    id: d.id,
                    position: at,
                },
            )
        }
    }
}

/// The workflow as drawn: the dragged block where the pointer has it.
fn shown(wf: &Workflow, drag: Option<&BlockDrag>, zoom: f64) -> Workflow {
    let mut wf = wf.clone();
    if let Some(d) = drag
        && let Some(b) = wf.blocks.iter_mut().find(|b| b.id == d.id)
    {
        let p = d.position(zoom);
        b.position = Position { x: p.x, y: p.y };
    }
    wf
}

/// The block drag of the open canvas, started by pressing a block.
#[derive(Clone, Copy)]
struct Moving(Signal<Option<BlockDrag>>);

/// State and queue of each block of the open canvas, read from disk (V31-02).
#[derive(Clone, Copy)]
pub struct BlockStates(pub Signal<Vec<BlockStatus>>);

impl BlockStates {
    /// Reads every block of the workflow in `dir` again; an unreadable one shows as running.
    pub fn reload(&mut self, dir: &Path) {
        self.0.set(snapshot::blocks(dir).unwrap_or_default());
    }
}

/// The jobs of the open workflow that wait for a plugin, read with the block states.
#[derive(Clone, Copy)]
pub struct ParkedJobs(pub Signal<Vec<ParkedJob>>);

/// Flips the switch of a block, by id (V31-01).
#[derive(Clone, Copy)]
struct Switch(Callback<String>);

/// The on/off switch at the top right of a card (V31-01). Pressing it neither selects nor drags.
fn switch_mark(id: &str, w: f64, on: bool, flip: Option<Callback<String>>) -> Element {
    let (id, key_id) = (id.to_owned(), id.to_owned());
    let cx = if on { w - 20.0 } else { w - 32.0 };
    let track = if on { "var(--ok)" } else { "var(--border-c)" };
    rsx! {
        g {
            role: "switch",
            "aria-checked": "{on}",
            "aria-label": t("block.switch"),
            "aria-disabled": "{flip.is_none()}",
            "data-role": "block-switch",
            tabindex: if flip.is_some() { "0" },
            style: if flip.is_some() { "cursor:pointer" },
            onpointerdown: |e: PointerEvent| e.stop_propagation(),
            onclick: move |_| {
                if let Some(f) = flip {
                    f.call(id.clone());
                }
            },
            onkeydown: move |e: KeyboardEvent| {
                // Its Tab and Enter are its own, not the canvas's (V24).
                e.stop_propagation();
                let press = e.key() == Key::Enter || e.key() == Key::Character(" ".into());
                if let (true, Some(f)) = (press, flip) {
                    e.prevent_default();
                    f.call(key_id.clone());
                }
            },
            rect { x: "{w - 40.0}", y: "10", width: "28", height: "16", rx: "8", style: "fill:{track}" }
            circle { cx: "{cx}", cy: "18", r: "6", style: "fill:white" }
        }
    }
}

/// The state chip above a card: "Tắt" when switched off, red with the waiting jobs on an error.
fn chip_mark(chip: Chip) -> Element {
    let (text, color) = match chip {
        Chip::Off => (t("block.off").to_owned(), "var(--warn)"),
        Chip::Error(n) => (format!("{n} {}", t("status.waiting")), "var(--err)"),
        Chip::Awaiting(n) => (
            format!("{} ({n})", t("approval.label")),
            crate::palette::Group::Approval.color(),
        ),
    };
    let width = 16.0 + 7.0 * text.chars().count() as f64;
    rsx! {
        g { "data-role": "block-chip", "data-chip": match chip { Chip::Off => "off", Chip::Error(_) => "error", Chip::Awaiting(_) => "awaiting" },
            rect { x: "0", y: "-24", width: "{width}", height: "20", rx: "10", style: "fill:{color}" }
            text { x: "8", y: "-10", font_size: "12", font_weight: "600", style: "fill:var(--accent-fg)", {text} }
        }
    }
}

/// The chip of a block whose jobs wait for its plugin: "Đang chờ:" with the reason of the
/// oldest one, and how many more wait (G7 item 30). Not an error, so it has the approval colour.
fn waiting_mark(text: &str, more: usize) -> Element {
    let mut text: String = text.chars().take(36).collect();
    if more > 0 {
        text.push_str(&format!(" (+{more})"));
    }
    let width = 16.0 + 7.0 * text.chars().count() as f64;
    let color = Group::Approval.color();
    rsx! {
        g { "data-role": "block-chip", "data-chip": "waiting",
            rect { x: "0", y: "-24", width: "{width}", height: "20", rx: "10", style: "fill:{color}" }
            text { x: "8", y: "-10", font_size: "12", font_weight: "600", style: "fill:var(--accent-fg)", {text} }
        }
    }
}

/// The name of the model an `ai` block uses, "Chưa chọn model" when it has none, and the stored
/// id when the list no longer holds it.
fn model_note(b: &Block) -> String {
    let id = b.config.get("model").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return t("config.no_model").to_owned();
    }
    let models = try_consume_context::<Context>()
        .and_then(|c| c.service::<ahw_core::ai::models::Models>("ai.models"))
        .and_then(|m| m.list().ok());
    models
        .and_then(|l| l.into_iter().find(|d| d.id == id))
        .map_or_else(|| id.to_owned(), |d| d.name)
}

/// Target summary shown on a `run_workflow` block card (G11 item 37).
fn run_workflow_note(b: &Block) -> String {
    let wf = b
        .config
        .get("workflow")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let blk = b
        .config
        .get("block")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let wf_label = if wf == ahw_core::engine::calling::SELF_WORKFLOW {
        t("rw.self_workflow")
    } else {
        wf
    };
    match (wf_label.is_empty(), blk.is_empty()) {
        (false, false) => format!("{wf_label} → {blk}"),
        (false, true) => wf_label.to_owned(),
        (true, _) => t("rw.workflow_pick").to_owned(),
    }
}

fn block_note(b: &Block, kind: &str) -> String {
    if b.kind == "ai" {
        return model_note(b);
    }
    if b.kind == "run_workflow" {
        return run_workflow_note(b);
    }
    if !b.title.is_empty() {
        return kind.to_owned();
    }
    match b.kind.as_str() {
        "manual_input" => "Nhập dữ liệu thủ công".to_owned(),
        "folder_watch" => "Theo dõi file mới trong thư mục".to_owned(),
        "process" => "Chạy lệnh / script xử lý".to_owned(),
        "if" => "Rẽ nhánh theo điều kiện".to_owned(),
        "split" => "Tách danh sách thành từng mục".to_owned(),
        "merge" => "Gom các nhánh xử lý".to_owned(),
        "write_files" => "Ghi kết quả ra thư mục".to_owned(),
        "approval" => "Tạm dừng chờ người duyệt".to_owned(),
        "run_workflow" => "Gọi một workflow khác hoặc chính nó".to_owned(),
        "ai" => "AI Agent xử lý và gọi tool".to_owned(),
        _ => kind.to_owned(),
    }
}

fn block_card(b: &Block, view: View, movable: bool) -> Element {
    let (w, h) = block_size(b.inputs.len(), b.outputs.len());
    let at = view.to_screen(origin(b));
    let name = display_name(b);
    let kind = kind_label(&b.kind);
    let select = try_consume_context::<Selected>().map(|s| s.0);
    let moving = try_consume_context::<Moving>().map(|m| m.0);
    let chosen_wire = try_consume_context::<ChosenWire>().map(|c| c.0);
    let chosen = select.is_some_and(|s| s.read().as_deref() == Some(b.id.as_str()));
    let (state, queued, inflight) = try_consume_context::<BlockStates>()
        .and_then(|s| s.0.read().iter().find(|x| x.id == b.id).cloned())
        .map_or((BlockState::Running, 0, 0), |s| {
            (s.state, s.queued, s.inflight)
        });
    let chip = block_chip(&b.kind, &state, queued, inflight);
    let failed = matches!(chip, Some(Chip::Error(_)));
    let parked: Vec<ParkedJob> = try_consume_context::<ParkedJobs>()
        .map(|p| (p.0.read().iter().filter(|j| j.block == b.id).cloned()).collect())
        .unwrap_or_default();
    let flip = try_consume_context::<Switch>()
        .filter(|_| movable)
        .map(|s| s.0);
    let id = b.id.clone();
    let start = origin(b);
    let label = if b.title.is_empty() {
        name.clone()
    } else {
        format!("{name} ({kind})")
    };
    let running = state == BlockState::Running;
    let group = Group::shown(&b.kind);
    let group_label = group.label().to_uppercase();
    let pill_w = 10.0 + 6.5 * group_label.chars().count() as f64;
    let kind_x = 12.0 + pill_w + 6.0;
    let note = block_note(b, &kind);
    let cursor = if movable { "cursor:move" } else { "" };
    rsx! {
        g {
            key: "{b.id}",
            role: "group",
            "aria-label": "{label}",
            "data-role": "block",
            "data-block": "{b.id}",
            "data-selected": "{chosen}",
            "data-movable": "{movable}",
            "data-failed": "{failed}",
            // The palette's group colour, set once so every mark below reads it as a variable.
            style: "--group:{group.color()};{cursor}",
            onpointerdown: move |e: PointerEvent| {
                if let Some(mut s) = select {
                    s.set(Some(id.clone()));
                }
                if let Some(mut c) = chosen_wire {
                    c.set(None);
                }
                if let (true, Some(mut m)) = (movable, moving) {
                    let c = e.client_coordinates();
                    m.set(Some(BlockDrag::new(id.clone(), start, Point::new(c.x, c.y))));
                }
            },
            transform: "translate({at.x:.2} {at.y:.2}) scale({view.zoom:.3})",
            opacity: if !running { "0.45" },
            title { "{name}" }
            rect {
                width: "{w}",
                height: "{h}",
                rx: "8",
                stroke_width: if chosen || failed { "2" } else { "1" },
                style: match (chosen, failed) {
                    (true, true) => "fill:color-mix(in srgb, var(--err) 14%, var(--surface));stroke:var(--accent-c)",
                    (true, false) => "fill:var(--surface);stroke:var(--accent-c)",
                    (false, true) => "fill:color-mix(in srgb, var(--err) 14%, var(--surface));stroke:var(--err)",
                    (false, false) => "fill:var(--surface);stroke:color-mix(in srgb, var(--group) 40%, var(--border-c))",
                },
            }
            rect {
                x: "1",
                y: "1",
                width: "{w - 2.0}",
                height: "55",
                rx: "7",
                style: "fill:color-mix(in srgb, var(--group) 10%, var(--surface))",
            }
            line {
                x1: "0",
                y1: "56",
                x2: "{w}",
                y2: "56",
                stroke_width: "1",
                style: "stroke:var(--border-c)",
            }
            rect {
                x: "12",
                y: "10",
                width: "{pill_w}",
                height: "15",
                rx: "4",
                style: "fill:color-mix(in srgb, var(--group) 14%, transparent)",
            }
            text {
                x: "17",
                y: "20.5",
                font_size: "9.5",
                font_weight: "700",
                letter_spacing: "0.5",
                style: "fill:var(--group)",
                "data-role": "block-group",
                {group_label.clone()}
            }
            text {
                x: "{kind_x}",
                y: "20.5",
                font_size: "10",
                font_family: "ui-monospace, Consolas, monospace",
                style: "fill:var(--text-muted)",
                "data-role": "block-kind",
                {fit(&b.kind, w - 48.0 - kind_x, 10.0)}
            }
            {switch_mark(&b.id, w, running, flip)}
            if let Some(c) = chip {
                {chip_mark(c)}
            } else if let Some(first) = parked.first() {
                {waiting_mark(&waiting_text(&first.reason, &name), parked.len() - 1)}
            }
            text {
                x: "12",
                y: "37",
                font_size: "12",
                font_weight: "700",
                style: "fill:var(--text)",
                "data-role": "block-name",
                {fit(&name, w - 24.0, 12.0)}
            }
            text {
                x: "12",
                y: "50",
                font_size: "11",
                style: "fill:var(--text-muted)",
                "data-role": "block-note",
                {fit(&note, w - 24.0, 11.0)}
            }
            {b.inputs.iter().enumerate().map(|(i, p)| port_mark(&b.id, start, p, Side::Input, i, movable))}
            {b.outputs.iter().enumerate().map(|(i, p)| port_mark(&b.id, start, p, Side::Output, i, movable))}
        }
    }
}

/// The picture of `wf` seen through `view`: grid (when `grid`), then wires, then blocks.
/// Blocks can be dragged only when `movable`.
pub fn drawing(wf: &Workflow, view: View, grid: bool, movable: bool) -> Element {
    let draft = try_consume_context::<Wiring>()
        .and_then(|w| w.0.read().clone())
        .map(|d| (d.line.start, d.line.position(view.zoom), d.ty))
        .or_else(|| {
            let k = try_consume_context::<KeyWiring>()?;
            let Some(KeyWire::To {
                from,
                ty,
                targets,
                at,
            }) = &*k.0.read()
            else {
                return None;
            };
            Some((
                endpoint(wf, from, Side::Output)?,
                endpoint(wf, targets.get(*at)?, Side::Input)?,
                ty.clone(),
            ))
        });
    let wires: Vec<Element> = wire_routes(wf, &block_rects(wf))
        .iter()
        .map(|(i, w, route)| wire_mark(w, *i, route, view))
        .collect();
    rsx! {
        if grid {
            {grid_layer(view)}
        }
        g { "data-role": "wires", {wires.into_iter()} }
        g { "data-role": "blocks", {wf.blocks.iter().map(|b| block_card(b, view, movable))} }
        if let Some((from, to, ty)) = draft {
            // Drawn over the ports but never hit, so the release lands on the port below.
            path {
                d: curve_d(from, to, view),
                fill: "none",
                stroke_width: "2",
                stroke_dasharray: "6 4",
                style: "stroke:{port_color(&ty)};pointer-events:none",
                role: "img",
                "aria-label": t("wire.draft"),
                "data-role": "wire-draft",
            }
        }
    }
}

/// Colour swatches from [`WIRE_COLORS`] and a delete button for the selected wire `w` (V23-05).
/// `act` gets the command and the key of the text shown if it is refused.
fn wire_tools(w: &Wire, act: Callback<(Command, &'static str)>) -> Element {
    let (from, to) = (w.from.clone(), w.to.clone());
    rsx! {
        div {
            class: "absolute right-3 top-3 flex items-center gap-1 rounded border border-[var(--border-c)] bg-[var(--surface)] p-1",
            role: "toolbar",
            "aria-label": t("wire.tools"),
            "data-role": "wire-tools",
            for (color, key) in WIRE_COLORS {
                button {
                    key: "{key}",
                    class: "h-8 w-8 rounded border-2 border-transparent aria-pressed:border-[var(--text)]",
                    r#type: "button",
                    title: t(key),
                    "aria-label": t(key),
                    "aria-pressed": "{w.color == color}",
                    "data-role": "wire-color",
                    "data-color": color,
                    onclick: {
                        let (from, to) = (from.clone(), to.clone());
                        move |_| {
                            act.call((
                                Command::SetWireColor {
                                    from: from.clone(),
                                    to: to.clone(),
                                    color: color.to_owned(),
                                },
                                "canvas.color_error",
                            ))
                        }
                    },
                    span {
                        class: "block h-full w-full rounded",
                        style: if color.is_empty() { "background:var(--text-muted)" } else { "background:{color}" },
                    }
                }
            }
            button {
                class: "rounded px-2 py-1 text-sm hover:bg-[var(--hover-bg)]",
                r#type: "button",
                "data-role": "wire-delete",
                onclick: {
                    let (from, to) = (from.clone(), to.clone());
                    move |_| {
                        act.call((
                            Command::Disconnect {
                                from: from.clone(),
                                to: to.clone(),
                            },
                            "canvas.disconnect_error",
                        ))
                    }
                },
                {t("wire.delete")}
            }
        }
    }
}

fn saved_view(dir: &Path) -> View {
    settings::load_view(dir).map_or_else(
        |_| View::default(),
        |v| View::new(Point::new(v.pan_x, v.pan_y), v.zoom),
    )
}

fn save_view(dir: &Path, v: View) {
    // Keeps the right column's tab and split, saved in the same file.
    let saved = SavedView {
        pan_x: v.pan.x,
        pan_y: v.pan.y,
        zoom: v.zoom,
        ..settings::load_view(dir).unwrap_or_default()
    };
    if let Err(e) = settings::save_view(dir, &saved) {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("view.json: {e}");
    }
}

/// Applies `cmd` to the workflow in `dir` and returns the result. A canvas that is not
/// `editable` (another process runs the workflow, V30-03) applies nothing.
fn edit(dir: &Path, ctx: Context, cmd: Command, editable: bool) -> Result<Workflow, String> {
    edit_in(&mut None, dir, ctx, cmd, editable)
}

/// Like [`edit`], with the canvas's own editor in `slot` (opened on first use), so the edit
/// joins its undo history.
fn edit_in(
    slot: &mut Option<Editor>,
    dir: &Path,
    ctx: Context,
    cmd: Command,
    editable: bool,
) -> Result<Workflow, String> {
    with_editor(slot, dir, ctx, editable, |ed| ed.apply(cmd).map(drop))
}

pub(crate) fn with_editor(
    slot: &mut Option<Editor>,
    dir: &Path,
    ctx: Context,
    editable: bool,
    f: impl FnOnce(&mut Editor) -> Result<(), CommandError>,
) -> Result<Workflow, String> {
    if !editable {
        return Err(t("engine.elsewhere").to_owned());
    }
    // Something else (the sidebar rename) changed the file since: start again from disk, so a
    // stale copy is never written back. Its history goes with it.
    if slot.as_ref().is_some_and(|ed| !is_fresh(ed, dir)) {
        *slot = None;
    }
    let ed = match slot {
        Some(ed) => ed,
        None => {
            slot.insert(Editor::open(dir, ctx, PortTypes::default()).map_err(|e| e.to_string())?)
        }
    };
    f(ed).map_err(|e| match e {
        CommandError::JobsPending { blocks, jobs } => t("canvas.jobs_pending")
            .replace("{blocks}", &blocks.join(", "))
            .replace("{jobs}", &jobs.to_string()),
        CommandError::Model(ModelError::TypeMismatch { from, to, .. }) => t("wire.type_mismatch")
            .replace("{from}", &type_label(&from))
            .replace("{to}", &type_label(&to)),
        CommandError::Model(ModelError::Cycle(blocks)) => {
            t("wire.cycle").replace("{blocks}", &blocks.join(", "))
        }
        e => e.to_string(),
    })?;
    Ok(ed.workflow().clone())
}

/// Whether `ed` still holds what `dir/workflow.json` holds. Bytes, not a parsed `Workflow`: a
/// float read back may differ in its last bit.
pub(crate) fn is_fresh(ed: &Editor, dir: &Path) -> bool {
    std::fs::read(dir.join("workflow.json")).ok() == serde_json::to_vec_pretty(ed.workflow()).ok()
}

/// `Ctrl + Z` undoes, `Ctrl + Y` redoes: `Some(true)` for redo, `Some(false)` for undo.
fn history_key(key: &Key, mods: Modifiers) -> Option<bool> {
    if mods != Modifiers::CONTROL {
        return None;
    }
    match key {
        Key::Character(c) if c.eq_ignore_ascii_case("z") => Some(false),
        Key::Character(c) if c.eq_ignore_ascii_case("y") => Some(true),
        _ => None,
    }
}

/// Undoes (or redoes) one step of the editor in `slot`. `None` when there is nothing to do;
/// a refusal carries the reason, ready to show.
fn history_step(
    slot: &mut Option<Editor>,
    dir: &Path,
    ctx: Context,
    editable: bool,
    redo: bool,
) -> Option<Result<Workflow, String>> {
    if !can_step(slot.as_ref(), redo) {
        return None;
    }
    let why = if redo {
        "canvas.redo_error"
    } else {
        "canvas.undo_error"
    };
    Some(
        with_editor(slot, dir, ctx, editable, |ed| {
            if redo { ed.redo() } else { ed.undo() }.map(drop)
        })
        .map_err(|e| format!("{} {e}", t(why))),
    )
}

/// Xếp gọn (V25): moves every block onto the grid without overlap, as one undo step. `None`
/// when every block is already in place.
fn tidy_step(
    slot: &mut Option<Editor>,
    dir: &Path,
    ctx: Context,
    editable: bool,
) -> Option<Result<Workflow, String>> {
    move_blocks(slot, dir, ctx, editable, |wf| tidy(&block_rects(wf)))
}

/// Where the first block goes in a workflow that has no positions.
const FIRST_AT: f64 = 40.0;

/// A file with no `position` on its blocks (the sample workflows) reads as every block at the
/// origin, all on top of each other.
fn unplaced(wf: &Workflow) -> bool {
    wf.blocks.len() > 1 && wf.blocks.iter().all(|b| b.position == Position::default())
}

/// The first layout of an [`unplaced`] workflow: a column from `FIRST_AT`, with no overlap.
fn first_layout(wf: &Workflow) -> Vec<Point> {
    let seeded: Vec<Rect> = block_rects(wf)
        .into_iter()
        .map(|r| Rect {
            x: FIRST_AT,
            y: FIRST_AT,
            ..r
        })
        .collect();
    tidy(&seeded)
}

/// Moves each block to the place `place` gives it, as one undo step. `None` when none moves.
fn move_blocks(
    slot: &mut Option<Editor>,
    dir: &Path,
    ctx: Context,
    editable: bool,
    place: impl FnOnce(&Workflow) -> Vec<Point>,
) -> Option<Result<Workflow, String>> {
    // Each press needs its own drag number, or it would join an earlier tidy left on top.
    static PRESS: AtomicU64 = AtomicU64::new(0);
    let press = PRESS.fetch_add(1, Ordering::Relaxed);
    let mut moved = false;
    let done = with_editor(slot, dir, ctx, editable, |ed| {
        let wf = ed.workflow();
        let moves: Vec<Command> = (wf.blocks.iter())
            .zip(place(wf))
            .filter(|(b, p)| b.position.x != p.x || b.position.y != p.y)
            .map(|(b, p)| Command::MoveBlock {
                id: b.id.clone(),
                position: Position { x: p.x, y: p.y },
            })
            .collect();
        moved = !moves.is_empty();
        moves
            .into_iter()
            .try_for_each(|m| ed.apply_drag(m, press).map(drop))
    });
    match done {
        Ok(_) if !moved => None,
        r => Some(r.map_err(|e| format!("{} {e}", t("canvas.tidy_error")))),
    }
}

fn can_step(ed: Option<&Editor>, redo: bool) -> bool {
    ed.is_some_and(|ed| {
        if redo {
            ed.history().can_redo()
        } else {
            ed.history().can_undo()
        }
    })
}

/// The chip beside the frame title: how many blocks and wires the workflow has.
fn count_label(wf: &Workflow) -> String {
    t("canvas.count")
        .replace("{blocks}", &wf.blocks.len().to_string())
        .replace("{wires}", &wf.wires.len().to_string())
}

/// A toolbar button of the frame head (32 high, 12 px text, as in the prototype).
const BUTTON: &str = "h-8 whitespace-nowrap rounded-md border border-[var(--border-c)] bg-[var(--surface-2)] px-2.5 text-xs font-medium hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50";

/// The undo and redo buttons; one with nothing to do is turned off.
fn history_buttons(can_undo: bool, can_redo: bool, step: Callback<bool>) -> Element {
    let class = BUTTON;
    rsx! {
        button {
            class,
            r#type: "button",
            "data-role": "undo",
            "aria-keyshortcuts": "Control+Z",
            title: format!("{} (Ctrl + Z)", t("canvas.undo")),
            disabled: !can_undo,
            onclick: move |_| step.call(false),
            {t("canvas.undo")}
        }
        button {
            class,
            r#type: "button",
            "data-role": "redo",
            "aria-keyshortcuts": "Control+Y",
            title: format!("{} (Ctrl + Y)", t("canvas.redo")),
            disabled: !can_redo,
            onclick: move |_| step.call(true),
            {t("canvas.redo")}
        }
    }
}

/// The canvas of the workflow in `dir`: drag the background to pan, wheel to zoom, a button to
/// fit. The view is remembered in the workflow's `state/view.json`.
#[component]
pub fn WorkflowCanvas(
    dir: PathBuf,
    grid: bool,
    #[props(default = true)] editable: bool,
) -> Element {
    let path = use_signal(|| dir.clone());
    // The Files pane in the right column reads this workflow's folder.
    let mut loaded = use_signal(|| catalog::open(&dir).map_err(|e| e.to_string()));
    let ctx = try_use_context::<Context>();
    let dragging = try_use_context::<Dragging>().map(|d| d.0);
    let mut view = use_signal(|| saved_view(&dir));
    let mut drag = use_signal(|| None::<(Point, Point)>);
    let mut mounted = use_signal(|| None::<Rc<MountedData>>);
    let mut selected = use_context_provider(|| Selected(Signal::new(None))).0;
    let focus = try_use_context::<Focus>();
    // A bell row pressed for a block of this workflow selects that block (V33-03).
    use_effect(move || {
        let Some(Focus(mut f)) = focus else { return };
        let here = f.read().as_ref().is_some_and(|(d, _)| *d == *path.peek());
        if here && let Some(block) = focus_for(&mut f.write(), &path.peek()) {
            selected.set(Some(block));
        }
    });
    let mut moving = use_context_provider(|| Moving(Signal::new(None))).0;
    let mut wiring = use_context_provider(|| Wiring(Signal::new(None))).0;
    let mut chosen_wire = use_context_provider(|| ChosenWire(Signal::new(None))).0;
    let mut key_wiring = use_context_provider(|| KeyWiring(Signal::new(None))).0;
    // Why the last move, delete or wire edit was refused (V22-04, V23).
    let mut notice = use_signal(|| None::<String>);
    // Kept while the canvas is open, so its undo history is too (V36). The window keeps it
    // where the action log page can undo in the same history (G5a T6).
    let mut editor = use_hook(|| crate::actions_page::editor_slot(&dir));
    // That page's undo: show the workflow the editor now holds.
    use_effect(move || {
        let held = (editor.read().as_ref())
            .filter(|ed| is_fresh(ed, &path.peek()))
            .map(|ed| ed.workflow().clone());
        let shown = loaded.peek().as_ref().ok().map(|wf| wf.revision);
        if let Some(wf) = held.filter(|wf| Some(wf.revision) != shown) {
            loaded.set(Ok(wf));
        }
    });
    // The assistant changed a workflow (G5d1 D7): show what is on disk now.
    let assistant_edits = try_use_context::<crate::assistant::Reload>();
    use_effect(move || {
        if let Some(r) = assistant_edits {
            r.0.read();
        }
        let shown = loaded.peek().as_ref().ok().map(|wf| wf.revision);
        if let Ok(wf) = catalog::open(&path.peek())
            && Some(wf.revision) != shown
            && shown.is_some()
        {
            loaded.set(Ok(wf));
        }
    });
    // A workflow whose blocks have no positions is laid out once, as it opens.
    use_hook(|| {
        let Some(ctx) = ctx.clone() else { return };
        let Ok(wf) = loaded.peek().clone() else {
            return;
        };
        if unplaced(&wf)
            && let Some(Ok(next)) =
                move_blocks(&mut editor.write(), &dir, ctx, editable, first_layout)
        {
            loaded.set(Ok(next));
        }
    });
    let mut states = use_context_provider(|| {
        BlockStates(Signal::new(snapshot::blocks(&dir).unwrap_or_default()))
    });
    let mut parked = use_context_provider(|| ParkedJobs(Signal::new(parked_in(&dir))));
    let ui = try_use_context::<Signal<UiState>>();
    // Any engine event can move a queue, pause a block, or park a job.
    use_effect(move || {
        if let Some(ui) = ui {
            ui.read();
        }
        states.reload(&path.peek());
        parked.0.set(parked_in(&path.peek()));
    });
    let pane_host = try_use_context::<PaneHost>();
    let flip = use_callback(move |id: String| {
        let Some(PaneHost(host)) = &pane_host else {
            return;
        };
        let on = states
            .0
            .peek()
            .iter()
            .any(|s| s.id == id && s.state != BlockState::Running);
        match switch_block(host, &path.peek(), &id, on) {
            Ok(_) => {
                states.reload(&path.peek());
                notice.set(None);
            }
            Err(e) => notice.set(Some(e)),
        }
    });
    use_context_provider(|| Switch(flip));
    let store = try_use_context::<Arc<SettingsStore>>();
    let rename_ctx = ctx.clone();
    let config_ctx = ctx.clone();
    let move_ctx = ctx.clone();
    let remove_ctx = ctx.clone();
    let wire_ctx = ctx.clone();
    // Applies a wire command; a refusal is shown with the reason, prefixed by `why`.
    let wire_edit = move |cmd: Command, why: &'static str| {
        let Some(ctx) = wire_ctx.clone() else {
            return;
        };
        let gone = matches!(cmd, Command::Disconnect { .. });
        match edit_in(&mut editor.write(), &path.read(), ctx, cmd, editable) {
            Ok(next) => {
                loaded.set(Ok(next));
                notice.set(None);
                if gone {
                    chosen_wire.set(None);
                }
            }
            Err(e) => notice.set(Some(format!("{} {e}", t(why)))),
        }
    };
    let mut tool_edit = wire_edit.clone();
    let act = use_callback(move |(cmd, why)| tool_edit(cmd, why));

    let wf = match &*loaded.read() {
        Ok(wf) => wf.clone(),
        Err(e) => {
            return rsx! {
                p { class: "p-6 text-[var(--err)]", role: "alert", "data-role": "canvas-error", {e.as_str()} }
            };
        }
    };
    let begin_pan = move |e: PointerEvent| {
        let c = e.client_coordinates();
        drag.set(Some((Point::new(c.x, c.y), view().pan)));
        selected.set(None);
        chosen_wire.set(None);
        notice.set(None);
    };
    let pan = move |e: PointerEvent| {
        let c = e.client_coordinates();
        if wiring.peek().is_some() {
            if let Some(d) = wiring.write().as_mut() {
                d.line.now = Point::new(c.x, c.y);
            }
        } else if moving.peek().is_some() {
            drag_step(
                &mut moving.write(),
                DragInput::To(Point::new(c.x, c.y)),
                view().zoom,
            );
        } else if let Some((from, pan0)) = drag() {
            view.write().pan = Point::new(pan0.x + c.x - from.x, pan0.y + c.y - from.y);
        }
    };
    let mut connect = wire_edit.clone();
    let end_pan = move |_: PointerEvent| {
        if drag.take().is_some() {
            save_view(&path.read(), view());
        }
        if wiring.peek().is_some() {
            if let Some(cmd) = wire_drop(&mut wiring.write()) {
                connect(cmd, "canvas.connect_error");
            }
            return;
        }
        if moving.peek().is_none() {
            return;
        }
        let Some(cmd) = drag_step(&mut moving.write(), DragInput::Release, view().zoom) else {
            return;
        };
        let Some(ctx) = move_ctx.clone() else { return };
        match edit_in(&mut editor.write(), &path.read(), ctx, cmd, editable) {
            Ok(next) => {
                loaded.set(Ok(next));
                notice.set(None);
            }
            Err(e) => notice.set(Some(format!("{} {e}", t("canvas.move_error")))),
        }
    };
    let remove = move |id: String| {
        let Some(ctx) = remove_ctx.clone() else {
            return;
        };
        match edit_in(
            &mut editor.write(),
            &path.read(),
            ctx,
            Command::RemoveBlock { id },
            editable,
        ) {
            Ok(next) => {
                loaded.set(Ok(next));
                selected.set(None);
                notice.set(None);
            }
            Err(e) => notice.set(Some(format!("{} {e}", t("canvas.remove_error")))),
        }
    };
    let end_leave = end_pan.clone();
    let mut key_remove = remove.clone();
    let mut key_edit = wire_edit.clone();
    let tidy_ctx = ctx.clone();
    let tidy_up = move |_| {
        let Some(ctx) = tidy_ctx.clone() else { return };
        match tidy_step(&mut editor.write(), &path.read(), ctx, editable) {
            Some(Ok(next)) => {
                loaded.set(Ok(next));
                notice.set(None);
            }
            Some(Err(e)) => notice.set(Some(e)),
            None => {}
        }
    };
    // The "Thêm khối" drawer: kept in memory only, closed at every start.
    let mut adding = use_signal(|| false);
    close_on_escape(adding);
    let mut inspector_hidden =
        use_signal(|| settings::load_panels(&dir).is_ok_and(|p| p.inspector_hidden));
    let toggle_inspector = move |_| {
        let hidden = !inspector_hidden();
        inspector_hidden.set(hidden);
        let panels = settings::Panels {
            inspector_hidden: hidden,
        };
        if let Err(e) = settings::save_panels(&path.read(), &panels) {
            // shortcut: printed only, until the notification bell (V33) can show it.
            eprintln!("panels.json: {e}");
        }
    };
    // Between 640 and 1279 px an open Files dock takes the place of this column (G6b Q1).
    let files_open =
        try_use_context::<crate::files_dock::DockCtx>().is_some_and(|c| c.0.read().shown);
    let history_ctx = ctx.clone();
    let step = use_callback(move |redo: bool| {
        let Some(ctx) = history_ctx.clone() else {
            return;
        };
        match history_step(&mut editor.write(), &path.read(), ctx, editable, redo) {
            Some(Ok(next)) => {
                loaded.set(Ok(next));
                notice.set(None);
            }
            Some(Err(e)) => notice.set(Some(e)),
            None => {}
        }
    });
    // Bound on the drawing only: the Inspector's text boxes and the canvas buttons sit outside
    // it and keep their own `Ctrl + Z`, `Tab` and `Enter` (V36-03, V24).
    let keys = move |e: KeyboardEvent| {
        if let Some(redo) = history_key(&e.key(), e.modifiers()) {
            e.prevent_default();
            step.call(redo);
            return;
        }
        let Ok(wf) = loaded.peek().clone() else {
            return;
        };
        let key = e.key();
        let shift = e.modifiers().contains(Modifiers::SHIFT);
        if (key_wiring.peek().is_some() || (editable && key == Key::Enter))
            && let Some(k) = wire_key(&key, shift)
        {
            e.prevent_default();
            let sel = selected.peek().clone();
            let cmd = key_wire(&wf, &mut key_wiring.write(), sel.as_deref(), k);
            if let Some(cmd) = cmd {
                key_edit(cmd, "canvas.connect_error");
            }
            return;
        }
        match key {
            Key::Escape => {
                drag_step(&mut moving.write(), DragInput::Cancel, 1.0);
                wiring.set(None);
            }
            Key::Delete if editable => match delete_command(selected(), chosen_wire()) {
                Some(Command::RemoveBlock { id }) => key_remove(id),
                Some(cmd) => key_edit(cmd, "canvas.disconnect_error"),
                None => {}
            },
            Key::Tab => {
                // Past the last block the focus leaves the canvas as usual.
                if let Some(id) = tab_block(&wf, selected().as_deref(), shift) {
                    e.prevent_default();
                    selected.set(Some(id));
                    chosen_wire.set(None);
                }
            }
            _ if editable => {
                if let Some(cmd) = selected().and_then(|id| nudge(&wf, &id, &key, shift)) {
                    e.prevent_default();
                    key_edit(cmd, "canvas.move_error");
                }
            }
            _ => {}
        }
    };
    let key_hint = match &*key_wiring.read() {
        Some(KeyWire::From { block, at }) => wf
            .blocks
            .iter()
            .find(|b| &b.id == block)
            .and_then(|b| b.outputs.get(*at))
            .map(|p| t("wire.key_from").replace("{port}", &format!("{block}.{}", p.name))),
        Some(KeyWire::To {
            from, targets, at, ..
        }) => Some(match targets.get(*at) {
            Some(to) => t("wire.key_to").replace("{from}", from).replace("{to}", to),
            None => t("wire.key_none").replace("{from}", from),
        }),
        None => None,
    };
    let zoom = move |e: WheelEvent| {
        // The pixel delta; WebView2 reports pixels, so line and page units need no care here.
        let factor = WHEEL_STEP.powf(-e.delta().strip_units().y / 100.0);
        let c = e.client_coordinates();
        let Some(m) = mounted() else { return };
        spawn(async move {
            if let Ok(r) = m.get_client_rect().await {
                let next = view().zoom_at(Point::new(c.x - r.origin.x, c.y - r.origin.y), factor);
                view.set(next);
                save_view(&path.read(), next);
            }
        });
    };
    // A drag from the palette ends here; one released elsewhere is dropped by the next press.
    let cancel_drag = move |_: PointerEvent| {
        if let Some(mut d) = dragging {
            d.set(None);
        }
    };
    let drop_block = move |e: PointerEvent| {
        let (Some(mut d), Some(ctx), Some(m)) = (dragging, ctx.clone(), mounted()) else {
            return;
        };
        let Some(kind) = d.take() else { return };
        let c = e.client_coordinates();
        spawn(async move {
            let Ok(r) = m.get_client_rect().await else {
                return;
            };
            let at = Point::new(c.x - r.origin.x, c.y - r.origin.y);
            let Some(cmd) = drop_command(&kind, at, (r.width(), r.height()), view()) else {
                return;
            };
            let added = edit_in(&mut editor.write(), &path.read(), ctx, cmd, editable);
            match added {
                Ok(next) => loaded.set(Ok(next)),
                // shortcut: printed only, until the notification bell (V33) can show it.
                Err(e) => eprintln!("{} {e}", t("canvas.add_error")),
            }
        });
    };
    let rename = move |(id, title): (String, String)| {
        let Some(ctx) = rename_ctx.clone() else {
            return;
        };
        match edit_in(
            &mut editor.write(),
            &path.read(),
            ctx,
            Command::RenameBlock { id, title },
            editable,
        ) {
            Ok(next) => loaded.set(Ok(next)),
            // shortcut: printed only, until the notification bell (V33) can show it.
            Err(e) => eprintln!("{} {e}", t("canvas.rename_error")),
        }
    };
    let set_config = move |(id, config): (String, Value)| {
        let Some(ctx) = config_ctx.clone() else {
            return;
        };
        match edit_in(
            &mut editor.write(),
            &path.read(),
            ctx,
            Command::SetBlockConfig { id, config },
            editable,
        ) {
            Ok(next) => loaded.set(Ok(next)),
            // shortcut: printed only, until the notification bell (V33) can show it.
            Err(e) => eprintln!("{} {e}", t("canvas.config_error")),
        }
    };
    let width = store
        .as_ref()
        .map_or(settings::DEFAULT_INSPECTOR_WIDTH, |s| {
            s.get().inspector_width
        });
    let remember_width = move |w: u32| {
        if let Some(s) = &store {
            save_width(s, w);
        }
    };
    let chosen = selected
        .read()
        .as_ref()
        .and_then(|id| wf.blocks.iter().find(|b| &b.id == id).cloned());
    let tools = chosen_wire
        .read()
        .as_ref()
        .and_then(|(f, to)| wf.wires.iter().find(|w| &w.from == f && &w.to == to))
        .filter(|_| editable)
        .map(|w| wire_tools(w, act));
    let fit_of = wf.clone();
    let fit = move |_| {
        let Some(m) = mounted() else { return };
        let rects = fit_rects(&fit_of);
        spawn(async move {
            if let Ok(r) = m.get_client_rect().await {
                let next = View::fit(&rects, (r.width(), r.height()), FIT_MARGIN);
                view.set(next);
                save_view(&path.read(), next);
            }
        });
    };

    // `-`, `+` and the percent button zoom about the middle of the drawing area.
    let set_zoom = move |next: fn(f64) -> f64| {
        let Some(m) = mounted() else { return };
        spawn(async move {
            if let Ok(r) = m.get_client_rect().await {
                let v = view();
                let next = v.zoom_to(Point::new(r.width() / 2.0, r.height() / 2.0), next(v.zoom));
                view.set(next);
                save_view(&path.read(), next);
            }
        });
    };
    let title = t("canvas.title");
    let workflow_name = if wf.name.is_empty() {
        path.read()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        wf.name.clone()
    };
    let button = BUTTON;
    let zoom_button = "h-8 px-2 hover:bg-[var(--hover-bg)]";

    rsx! {
        section {
            class: "m-3 flex min-h-0 min-w-0 flex-1 flex-col gap-3 max-sm:flex-none rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3",
            "aria-label": title,
            "data-role": "canvas-frame",
            div {
                class: "flex flex-wrap items-start justify-between gap-2",
                "data-role": "frame-head",
                div {
                    div { class: "flex flex-wrap items-center gap-2",
                        h2 { class: "text-sm font-semibold", {title} }
                        span {
                            class: "rounded border border-[var(--border-c)] bg-[var(--surface-2)] px-2 py-0.5 font-mono text-xs tabular-nums text-[var(--text-muted)]",
                            "data-role": "count",
                            {count_label(&wf)}
                        }
                    }
                    p { class: "mt-0.5 text-xs text-[var(--text-muted)]", {t("canvas.hint")} }
                }
                div {
                    class: "ml-auto flex flex-wrap items-center gap-1.5",
                    role: "toolbar",
                    "aria-label": t("canvas.toolbar"),
                    "data-role": "frame-toolbar",
                    div { class: "inline-flex items-center overflow-hidden rounded-md border border-[var(--border-c)] bg-[var(--surface-2)] text-xs",
                        button {
                            class: zoom_button,
                            r#type: "button",
                            "data-role": "zoom-out",
                            "aria-label": t("canvas.zoom_out"),
                            title: t("canvas.zoom_out"),
                            onclick: move |_| set_zoom(|z| z - ZOOM_STEP),
                            "-"
                        }
                        button {
                            class: "h-8 border-x border-[var(--border-c)] px-2 font-mono tabular-nums hover:bg-[var(--hover-bg)]",
                            r#type: "button",
                            "data-role": "zoom-pct",
                            title: t("canvas.zoom_reset"),
                            onclick: move |_| set_zoom(|_| 1.0),
                            {format!("{}%", zoom_percent(view().zoom))}
                        }
                        button {
                            class: zoom_button,
                            r#type: "button",
                            "data-role": "zoom-in",
                            "aria-label": t("canvas.zoom_in"),
                            title: t("canvas.zoom_in"),
                            onclick: move |_| set_zoom(|z| z + ZOOM_STEP),
                            "+"
                        }
                    }
                    button {
                        class: button,
                        r#type: "button",
                        "data-role": "fit",
                        onclick: fit,
                        {t("canvas.fit")}
                    }
                    button {
                        class: button,
                        r#type: "button",
                        "data-role": "toggle-inspector",
                        "aria-pressed": (!inspector_hidden()).to_string(),
                        onclick: toggle_inspector,
                        if inspector_hidden() {
                            {t("canvas.show_inspector")}
                        } else {
                            {t("canvas.hide_inspector")}
                        }
                    }
                    button {
                        class: "h-8 whitespace-nowrap rounded-md bg-[var(--accent-c)] px-2.5 text-xs font-medium text-[var(--accent-fg)] disabled:cursor-not-allowed disabled:opacity-50",
                        r#type: "button",
                        "data-role": "add-block",
                        "aria-expanded": adding().to_string(),
                        disabled: !editable,
                        onclick: move |_| adding.set(!adding()),
                        {t("canvas.add")}
                    }
                    button {
                        class: button,
                        r#type: "button",
                        "data-role": "tidy",
                        disabled: !editable,
                        onclick: tidy_up,
                        {t("canvas.tidy")}
                    }
                    {history_buttons(
                        editable && can_step(editor.read().as_ref(), false),
                        editable && can_step(editor.read().as_ref(), true),
                        step,
                    )}
                }
            }
        div {
            class: "relative min-h-0 flex-1 select-none overflow-hidden max-sm:min-h-64 rounded-lg border border-[var(--border-c)] bg-[var(--bg)]",
            "data-role": "canvas",
            onmounted: move |e| mounted.set(Some(e.data())),
            onwheel: zoom,
            onpointerdown: cancel_drag,
            onpointerup: drop_block,
            svg {
                class: "h-full w-full",
                role: "group",
                "aria-label": t("canvas.label"),
                style: "touch-action:none",
                // Focusable, so the keys reach it after a block is pressed or on `Tab` (V24).
                tabindex: "0",
                "data-role": "canvas-keys",
                onkeydown: keys,
                onpointermove: pan,
                onpointerup: end_pan,
                onpointerleave: end_leave,
                rect {
                    "data-role": "canvas-bg",
                    width: "100%",
                    height: "100%",
                    fill: "transparent",
                    style: "cursor:grab",
                    onpointerdown: begin_pan,
                }
                {drawing(&shown(&wf, moving.read().as_ref(), view().zoom), view(), grid, editable)}
            }
            div { class: "absolute left-3 top-3 flex max-w-[60%] flex-col items-start gap-2",
                if let Some(n) = notice() {
                    p {
                        class: "rounded border border-[var(--err)] bg-[var(--surface)] px-3 py-1.5 text-sm text-[var(--err)]",
                        role: "alert",
                        "data-role": "canvas-notice",
                        {n}
                    }
                }
                if let Some(h) = key_hint {
                    p {
                        class: "rounded border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-sm",
                        role: "status",
                        "data-role": "key-wire-hint",
                        {h}
                    }
                }
            }
            {tools}
            if adding() && editable {
                AddDrawer { on_close: move |()| adding.set(false) }
            }
        }
        }
        if !inspector_hidden() {
            div { class: if files_open { "hidden xl:contents" } else { "contents" }, "data-role": "inspector-slot",
            Inspector {
                dir: path(),
                block: chosen,
                width,
                on_width: remember_width,
                on_rename: rename,
                on_config: set_config,
                on_delete: remove,
                locked: !editable,
                workflow: workflow_name,
            }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashMap};

    #[component]
    fn Drawing(workflow: Workflow, view: View, grid: bool) -> Element {
        rsx! { svg { {drawing(&workflow, view, grid, true)} } }
    }

    fn render<P: Clone + 'static>(app: fn(P) -> Element, props: P) -> String {
        let mut dom = VirtualDom::new_with_props(app, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn html(wf: &Workflow, view: View, grid: bool) -> String {
        render(
            Drawing,
            DrawingProps {
                workflow: wf.clone(),
                view,
                grid,
            },
        )
    }

    fn block_json(
        id: &str,
        kind: &str,
        title: &str,
        x: f64,
        y: f64,
        ins: &[&str],
        outs: &[&str],
    ) -> String {
        let ports = |p: &[&str]| {
            let list: Vec<_> = p
                .iter()
                .map(|s| {
                    let (name, ty) = s.split_once(':').unwrap();
                    format!(r#"{{"name":"{name}","type":"{ty}"}}"#)
                })
                .collect();
            list.join(",")
        };
        format!(
            r#"{{"id":"{id}","kind":"{kind}","title":"{title}","position":{{"x":{x},"y":{y}}},"inputs":[{}],"outputs":[{}]}}"#,
            ports(ins),
            ports(outs)
        )
    }

    fn workflow(blocks: &[String], wires: &[(String, String)]) -> Workflow {
        let wires: Vec<_> = wires
            .iter()
            .map(|(f, t)| format!(r#"{{"from":"{f}","to":"{t}"}}"#))
            .collect();
        Workflow::from_json(&format!(
            r#"{{"schema_version":1,"blocks":[{}],"wires":[{}]}}"#,
            blocks.join(","),
            wires.join(",")
        ))
        .unwrap()
    }

    /// Opening tag of every element carrying `data-role="<role>"`.
    fn tags<'a>(html: &'a str, role: &str) -> Vec<&'a str> {
        let needle = format!("data-role=\"{role}\"");
        html.match_indices(&needle)
            .map(|(at, _)| {
                let start = html[..at].rfind('<').unwrap();
                &html[start..at + html[at..].find('>').unwrap()]
            })
            .collect()
    }

    fn attr<'a>(tag: &'a str, name: &str) -> &'a str {
        let from = tag
            .find(&format!(" {name}=\""))
            .unwrap_or_else(|| panic!("no {name} in {tag}"))
            + name.len()
            + 3;
        &tag[from..from + tag[from..].find('"').unwrap()]
    }

    fn two_blocks() -> Workflow {
        workflow(
            &[
                block_json(
                    "a",
                    "manual_input",
                    "Nhập đơn",
                    30.0,
                    50.0,
                    &[],
                    &["text:json", "file:file"],
                ),
                block_json("b", "process", "", 300.0, 80.0, &["in:json"], &["out:json"]),
            ],
            &[("a.text".into(), "b.in".into())],
        )
    }

    #[test]
    fn v20_01_each_block_is_a_named_element_and_each_wire_a_path() {
        let h = html(&two_blocks(), View::default(), false);
        let blocks = tags(&h, "block");
        assert_eq!(blocks.len(), 2);
        assert!(blocks.iter().all(|b| attr(b, "role") == "group"));
        let (titled, plain) = (attr(blocks[0], "aria-label"), attr(blocks[1], "aria-label"));
        assert!(
            titled.contains("Nhập đơn") && titled.contains(&kind_label("manual_input")),
            "{titled}"
        );
        assert_eq!(
            plain,
            kind_label("process"),
            "no title: the type's label names it"
        );
        assert_eq!(h.matches("<path").count(), 1);
        assert_eq!(tags(&h, "wire").len(), 1);
    }

    #[test]
    fn v20_02_ports_carry_their_type_and_colour_follows_the_type() {
        let wf = workflow(
            &[block_json(
                "a",
                "x",
                "",
                0.0,
                0.0,
                &["a:text", "b:json", "c:file"],
                &["d:text", "e:image", "f:folder", "g:my_type", "h:other_type"],
            )],
            &[],
        );
        let h = html(&wf, View::default(), false);
        let ports = tags(&h, "port");
        assert_eq!(ports.len(), 8);
        let mut colours: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        for p in &ports {
            colours
                .entry(attr(p, "data-port-type"))
                .or_default()
                .insert(attr(p, "fill"));
        }
        assert_eq!(colours.len(), 7);
        assert!(
            colours.values().all(|c| c.len() == 1),
            "same type, same colour"
        );
        let all: BTreeSet<_> = colours
            .values()
            .map(|c| *c.iter().next().unwrap())
            .collect();
        assert_eq!(all.len(), 7, "different types, different colours");
    }

    #[test]
    fn v20_03_block_places_are_position_times_zoom_plus_pan() {
        let view = View::new(Point::new(7.0, 9.0), 2.0);
        let h = html(&two_blocks(), view, false);
        let blocks = tags(&h, "block");
        assert_eq!(
            attr(blocks[0], "transform"),
            "translate(67.00 109.00) scale(2.000)"
        );
        assert_eq!(
            attr(blocks[1], "transform"),
            "translate(607.00 169.00) scale(2.000)"
        );
        // The wire starts on the first block's `text` port, also in screen space.
        let from = port_position(Point::new(30.0, 50.0), Side::Output, 0);
        let d = attr(tags(&h, "wire")[0], "d");
        assert!(
            d.starts_with(&format!(
                "M{:.1} {:.1}",
                from.x * 2.0 + 7.0,
                from.y * 2.0 + 9.0
            )),
            "{d}"
        );
    }

    #[test]
    fn v20_04_the_grid_shows_or_hides_with_the_setting() {
        let wf = two_blocks();
        assert_eq!(tags(&html(&wf, View::default(), true), "grid").len(), 1);
        assert!(tags(&html(&wf, View::default(), false), "grid").is_empty());
    }

    #[test]
    fn v20_05_one_hundred_blocks_and_two_hundred_wires_in_one_go() {
        let blocks: Vec<_> = (0..100)
            .map(|i| {
                block_json(
                    &format!("b{i}"),
                    "process",
                    "",
                    f64::from(i % 10) * 200.0,
                    f64::from(i / 10) * 100.0,
                    &["in:json"],
                    &["out:json"],
                )
            })
            .collect();
        let wires: Vec<_> = (0..200)
            .map(|i| {
                (
                    format!("b{}.out", i % 100),
                    format!("b{}.in", (i * 7 + 1) % 100),
                )
            })
            .collect();
        let h = html(&workflow(&blocks, &wires), View::default(), false);
        assert_eq!(tags(&h, "block").len(), 100);
        assert_eq!(h.matches("<path").count(), 200);
    }

    #[test]
    fn a_wire_to_a_missing_port_is_left_out() {
        let wf = workflow(
            &[block_json("a", "process", "", 0.0, 0.0, &[], &["out:json"])],
            &[("a.out".into(), "ghost.in".into())],
        );
        assert!(tags(&html(&wf, View::default(), false), "wire").is_empty());
    }

    #[test]
    fn port_colours_are_stable_and_built_in_types_differ() {
        assert_eq!(port_color("my_type"), port_color("my_type"));
        let builtin: BTreeSet<_> = ["text", "json", "file", "image", "folder"]
            .map(port_color)
            .into_iter()
            .collect();
        assert_eq!(builtin.len(), 5);
        assert!(!builtin.contains(&port_color("my_type")));
    }

    /// Inner text of the first element in `card` carrying `data-role="<role>"`.
    fn text_of<'a>(card: &'a str, role: &str) -> &'a str {
        let at = card.find(&format!("data-role=\"{role}\"")).unwrap();
        let open = at + card[at..].find('>').unwrap() + 1;
        &card[open..open + card[open..].find('<').unwrap()]
    }

    fn opening<'a>(card: &'a str, role: &str) -> &'a str {
        tags(card, role)[0]
    }

    /// One block per group: manual_input, process, if, write_files.
    fn four_groups() -> Workflow {
        workflow(
            &[
                block_json("a", "manual_input", "", 0.0, 0.0, &[], &["out:text"]),
                block_json("b", "process", "Chạy", 300.0, 0.0, &["in:text"], &[]),
                block_json("c", "if", "", 600.0, 0.0, &[], &[]),
                block_json("d", "write_files", "", 900.0, 0.0, &[], &[]),
            ],
            &[],
        )
    }

    #[test]
    fn b02_the_header_names_the_group_in_its_palette_colour_and_the_kind_in_monospace() {
        use crate::palette::Group;
        let h = html(&four_groups(), View::default(), false);
        for (id, kind) in [
            ("a", "manual_input"),
            ("b", "process"),
            ("c", "if"),
            ("d", "write_files"),
        ] {
            let c = card(&h, id);
            let g = Group::of(kind);
            assert_eq!(text_of(c, "block-group"), g.label().to_uppercase());
            assert!(c.contains(&format!("--group:{}", g.color())), "{c}");
            assert!(attr(opening(c, "block-group"), "style").contains("var(--group)"));
            assert_eq!(text_of(c, "block-kind"), kind);
            assert!(attr(opening(c, "block-kind"), "font-family").contains("monospace"));
        }
        let labels: BTreeSet<_> = ["a", "b", "c", "d"]
            .iter()
            .map(|id| text_of(card(&h, id), "block-group"))
            .collect();
        assert_eq!(labels.len(), 4);
    }

    #[test]
    fn b03_name_12_bold_note_11_cut_to_the_width_and_the_full_name_on_hover() {
        let long = "Theo dõi thư mục đơn hàng gửi về từ khách mỗi sáng";
        let wf = workflow(
            &[
                block_json("a", "process", long, 0.0, 0.0, &[], &[]),
                block_json("b", "process", "Theo dõi thư mục", 300.0, 0.0, &[], &[]),
            ],
            &[],
        );
        let h = html(&wf, View::default(), false);
        let (a, b) = (card(&h, "a"), card(&h, "b"));
        let name = opening(a, "block-name");
        assert_eq!(
            (attr(name, "font-size"), attr(name, "font-weight")),
            ("12", "700")
        );
        assert_eq!(attr(opening(a, "block-note"), "font-size"), "11");
        let cut = text_of(a, "block-name");
        assert!(
            cut.ends_with('…') && cut.chars().count() < long.chars().count(),
            "{cut}"
        );
        assert!(long.starts_with(cut.trim_end_matches('…')));
        // 12px bold is about 7.2px a letter; the name keeps 12px of padding on each side.
        assert!(cut.chars().count() as f64 * 7.2 <= 228.0 - 24.0);
        assert_eq!(
            text_of(b, "block-name"),
            "Theo dõi thư mục",
            "fits: not cut"
        );
        assert!(a.contains(&format!("<title>{long}</title>")), "{a}");
    }

    #[test]
    fn b04_the_switch_sits_at_the_right_of_the_header_inside_the_card() {
        let h = html(&four_groups(), View::default(), false);
        let c = card(&h, "a");
        let at = c.find("data-role=\"block-switch\"").unwrap();
        let track = &c[at..][c[at..].find("<rect").unwrap()..];
        let num = |n| attr(track, n).parse::<f64>().unwrap();
        assert!(num("x") > 228.0 / 2.0, "right half");
        assert!(num("x") >= 0.0 && num("x") + num("width") <= 228.0);
        assert!(
            num("y") >= 0.0 && num("y") + num("height") <= 56.0,
            "in the header"
        );
    }

    #[test]
    fn b05_off_is_45_percent_running_is_not_chosen_is_accent_failed_is_red() {
        let (workflow, states) = three_states();
        let h = render(
            Stated,
            StatedProps {
                workflow: workflow.clone(),
                states,
                movable: true,
            },
        );
        let open = |id: &str| {
            tags(&h, "block")
                .into_iter()
                .find(|b| b.contains(&format!("data-block=\"{id}\"")))
                .unwrap()
        };
        assert!(!open("a").contains(" opacity="), "running: not dimmed");
        assert_eq!(attr(open("b"), "opacity"), "0.45");
        assert!(card(&h, "c").contains("stroke:var(--err)"));
        let chosen = render(
            Chosen,
            ChosenProps {
                workflow,
                chosen: Some("a".into()),
            },
        );
        assert!(card(&chosen, "a").contains("stroke:var(--accent-c)"));
        assert!(!card(&chosen, "b").contains("stroke:var(--accent-c)"));
    }

    #[test]
    fn b06_input_labels_left_output_labels_right_none_past_half_the_card() {
        let wf = workflow(
            &[block_json(
                "a",
                "process",
                "",
                0.0,
                0.0,
                &["a_very_long_input_port_name:text", "in:json"],
                &["an_even_longer_output_port_name:text", "out:json"],
            )],
            &[],
        );
        let h = html(&wf, View::default(), false);
        let labels = tags(&h, "port-label");
        assert_eq!(labels.len(), 4);
        for l in labels {
            let x: f64 = attr(l, "x").parse().unwrap();
            let at = h.find(l).unwrap() + l.len() + 1;
            let text = &h[at..at + h[at..].find('<').unwrap()];
            // 11px is about 6.6px a letter.
            let width = text.chars().count() as f64 * 6.6;
            match attr(l, "text-anchor") {
                "start" => assert!(x >= 0.0 && x + width <= 228.0 / 2.0, "{text}"),
                "end" => assert!(x <= 228.0 && x - width >= 228.0 / 2.0, "{text}"),
                other => panic!("anchor {other}"),
            }
        }
        assert!(
            h.contains(">in<") && h.contains(">out<"),
            "short names stay whole"
        );
    }

    #[test]
    fn b07_one_hundred_titled_blocks_of_every_group_draw_in_one_go() {
        let kinds = ["manual_input", "process", "if", "write_files"];
        let blocks: Vec<_> = (0..100)
            .map(|i| {
                block_json(
                    &format!("b{i}"),
                    kinds[i % 4],
                    &format!("Khối số {i}"),
                    (i % 10) as f64 * 300.0,
                    (i / 10) as f64 * 120.0,
                    &["in:json"],
                    &["out:json"],
                )
            })
            .collect();
        let wires: Vec<_> = (0..200)
            .map(|i| {
                (
                    format!("b{}.out", i % 100),
                    format!("b{}.in", (i * 7 + 1) % 100),
                )
            })
            .collect();
        let h = html(&workflow(&blocks, &wires), View::default(), false);
        assert_eq!(tags(&h, "block").len(), 100);
        assert_eq!(tags(&h, "block-group").len(), 100);
        assert_eq!(h.matches("<title>").count(), 100);
        assert_eq!(h.matches("<path").count(), 200);
    }

    #[test]
    fn b08_card_graphics_use_theme_variables_only() {
        let (workflow, states) = three_states();
        let stated = render(
            Stated,
            StatedProps {
                workflow,
                states,
                movable: true,
            },
        );
        let groups = html(&four_groups(), View::default(), false);
        for h in [&stated, &groups] {
            let mut rest = h.to_string();
            // Port dots keep their per-type colour (G2 V20-02); the group colour is set once as `--group`.
            for p in tags(h, "port") {
                rest = rest.replace(p, "");
            }
            for g in crate::palette::GROUPS {
                rest = rest.replace(&format!("--group:{}", g.color()), "");
            }
            assert!(!rest.contains('#'), "hard-coded colour in {rest}");
        }
    }

    #[component]
    fn Open(dir: PathBuf, grid: bool, editable: bool) -> Element {
        rsx! { WorkflowCanvas { dir, grid, editable } }
    }

    /// The drawing with block `chosen` selected, as a press on it leaves it.
    #[component]
    fn Chosen(workflow: Workflow, chosen: Option<String>) -> Element {
        use_context_provider(|| Selected(Signal::new(chosen)));
        rsx! { svg { {drawing(&workflow, View::default(), false, true)} } }
    }

    fn selected_blocks(wf: &Workflow, chosen: Option<&str>) -> Vec<String> {
        let h = render(
            Chosen,
            ChosenProps {
                workflow: wf.clone(),
                chosen: chosen.map(str::to_owned),
            },
        );
        tags(&h, "block")
            .into_iter()
            .filter(|b| attr(b, "data-selected") == "true")
            .map(|b| attr(b, "data-block").to_owned())
            .collect()
    }

    #[test]
    fn v22_01_the_pressed_block_is_marked_and_a_background_press_clears_it() {
        let wf = two_blocks();
        assert_eq!(selected_blocks(&wf, Some("b")), ["b"]);
        // A press on the background sets the selection to none: nothing is marked.
        assert!(selected_blocks(&wf, None).is_empty());
        let h = html(&wf, View::default(), false);
        assert!(
            tags(&h, "block")
                .iter()
                .all(|b| attr(b, "data-selected") == "false")
        );
    }

    #[test]
    fn v22_02_a_drag_follows_the_pointer_over_zoom_and_writes_one_snapped_move_on_release() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("workflow.json"),
            serde_json_string(&two_blocks()),
        )
        .unwrap();
        let wf = catalog::open(dir.path()).unwrap();
        let zoom = 2.0;
        let mut drag = Some(BlockDrag::new(
            "a".into(),
            Point::new(30.0, 50.0),
            Point::new(100.0, 100.0),
        ));
        for p in [(120.0, 110.0), (140.0, 125.0), (150.0, 131.0)] {
            assert_eq!(
                drag_step(&mut drag, DragInput::To(Point::new(p.0, p.1)), zoom),
                None,
                "no command while the pointer moves"
            );
        }
        let live = shown(&wf, drag.as_ref(), zoom);
        assert_eq!(
            (live.blocks[0].position.x, live.blocks[0].position.y),
            (55.0, 65.5),
            "30 + 50 / 2, 50 + 31 / 2: not yet on the grid"
        );
        let cmd = drag_step(&mut drag, DragInput::Release, zoom);
        assert_eq!(
            cmd,
            Some(Command::MoveBlock {
                id: "a".into(),
                position: Position { x: 60.0, y: 70.0 },
            })
        );
        assert_eq!(drag, None);
        assert_eq!(
            drag_step(&mut drag, DragInput::Release, zoom),
            None,
            "one drag, one command"
        );

        let moved = edit(dir.path(), Context::new(), cmd.unwrap(), true).unwrap();
        assert_eq!(
            (moved.blocks[0].position.x, moved.blocks[0].position.y),
            (60.0, 70.0)
        );
        let on_disk = catalog::open(dir.path()).unwrap();
        assert_eq!(on_disk.blocks[0].position.x, 60.0, "the place is saved");
        assert_eq!(on_disk.revision, wf.revision + 1, "one write");

        // A press without a move writes nothing.
        let mut click = Some(BlockDrag::new(
            "b".into(),
            Point::new(300.0, 80.0),
            Point::new(5.0, 5.0),
        ));
        assert_eq!(drag_step(&mut click, DragInput::Release, 1.0), None);
    }

    #[test]
    fn v22_03_esc_while_dragging_puts_the_block_back_and_sends_nothing() {
        let wf = two_blocks();
        let mut drag = Some(BlockDrag::new(
            "a".into(),
            Point::new(30.0, 50.0),
            Point::new(0.0, 0.0),
        ));
        drag_step(&mut drag, DragInput::To(Point::new(200.0, 90.0)), 1.0);
        assert_ne!(shown(&wf, drag.as_ref(), 1.0), wf, "it moved while dragged");
        assert_eq!(drag_step(&mut drag, DragInput::Cancel, 1.0), None);
        assert_eq!(drag, None);
        assert_eq!(shown(&wf, drag.as_ref(), 1.0), wf, "back where it was");
        assert_eq!(
            drag_step(&mut drag, DragInput::Release, 1.0),
            None,
            "the release after Esc sends nothing"
        );
    }

    #[test]
    fn v22_04_delete_removes_the_block_and_a_guard_refusal_says_why_and_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workflow.json");
        std::fs::write(&file, serde_json_string(&two_blocks())).unwrap();
        let remove = |id: &str| Command::RemoveBlock { id: id.into() };

        ahw_core::store::Queue::open(dir.path(), "b")
            .unwrap()
            .push("job-1", b"{}")
            .unwrap();
        let before = std::fs::read(&file).unwrap();
        let why = edit(dir.path(), Context::new(), remove("b"), true).unwrap_err();
        assert_eq!(
            why,
            t("canvas.jobs_pending")
                .replace("{blocks}", "b")
                .replace("{jobs}", "1")
        );
        assert_eq!(std::fs::read(&file).unwrap(), before, "the block stays");

        let left = edit(dir.path(), Context::new(), remove("a"), true).unwrap();
        assert_eq!(left.blocks.len(), 1);
        assert_eq!(left.blocks[0].id, "b");
        assert!(left.wires.is_empty(), "its wires go with it");
        assert_eq!(catalog::open(dir.path()).unwrap().blocks.len(), 1);
    }

    #[test]
    fn v22_05_a_canvas_locked_elsewhere_cannot_drag_or_delete() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workflow.json");
        std::fs::write(&file, serde_json_string(&two_blocks())).unwrap();
        let open = |editable| {
            render(
                Open,
                OpenProps {
                    dir: dir.path().to_path_buf(),
                    grid: false,
                    editable,
                },
            )
        };
        let locked = open(false);
        let blocks = tags(&locked, "block");
        assert_eq!(blocks.len(), 2);
        assert!(blocks.iter().all(|b| attr(b, "data-movable") == "false"));
        assert!(!locked.contains("cursor:move"));
        assert!(
            tags(&open(true), "block")
                .iter()
                .all(|b| attr(b, "data-movable") == "true")
        );

        let before = std::fs::read(&file).unwrap();
        for cmd in [
            Command::MoveBlock {
                id: "a".into(),
                position: Position { x: 0.0, y: 0.0 },
            },
            Command::RemoveBlock { id: "a".into() },
        ] {
            assert_eq!(
                edit(dir.path(), Context::new(), cmd, false).unwrap_err(),
                t("engine.elsewhere")
            );
        }
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[test]
    fn the_canvas_draws_the_workflow_folder_with_its_saved_view() {
        let dir = tempfile::tempdir().unwrap();
        let wf = two_blocks();
        std::fs::write(dir.path().join("workflow.json"), serde_json_string(&wf)).unwrap();
        let saved = SavedView {
            pan_x: 7.0,
            pan_y: 9.0,
            zoom: 2.0,
            ..SavedView::default()
        };
        settings::save_view(dir.path(), &saved).unwrap();

        let h = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: true,
                editable: true,
            },
        );
        assert_eq!(tags(&h, "block").len(), 2);
        assert_eq!(
            attr(tags(&h, "block")[0], "transform"),
            "translate(67.00 109.00) scale(2.000)"
        );
        assert_eq!(tags(&h, "fit").len(), 1);
        assert!(h.contains(t("canvas.fit")));

        let broken = tempfile::tempdir().unwrap();
        let h = render(
            Open,
            OpenProps {
                dir: broken.path().to_path_buf(),
                grid: true,
                editable: true,
            },
        );
        assert_eq!(tags(&h, "canvas-error").len(), 1);
    }

    #[test]
    fn fl12_moving_the_canvas_keeps_the_saved_tab_and_split() {
        let dir = tempfile::tempdir().unwrap();
        let saved = SavedView {
            dock: settings::Dock::Files,
            files_split: true,
            ..SavedView::default()
        };
        settings::save_view(dir.path(), &saved).unwrap();

        save_view(dir.path(), View::new(Point::new(4.0, -6.0), 1.5));

        let read = settings::load_view(dir.path()).unwrap();
        assert_eq!((read.pan_x, read.pan_y, read.zoom), (4.0, -6.0, 1.5));
        assert_eq!(read.dock, settings::Dock::Files);
        assert!(read.files_split);
    }

    // G6b U3, U12, U15 (docs/specs/G6b-khung-files-toan-app/tests.md).

    #[component]
    fn WithDock(dir: PathBuf, shown: bool) -> Element {
        use_context_provider(|| {
            let data = dir.join("data");
            let mut m = crate::files_model::DockModel::new(
                data,
                Default::default(),
                &crate::files_dock::RealFs,
            );
            m.shown = shown;
            crate::files_dock::DockCtx(Signal::new(m))
        });
        rsx! { WorkflowCanvas { dir, grid: false, editable: true } }
    }

    fn canvas_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("workflow.json"),
            serde_json_string(&two_blocks()),
        )
        .unwrap();
        dir
    }

    #[test]
    fn g6b_u3_the_canvas_column_has_no_tab_row_and_no_files_pane() {
        let dir = canvas_dir();
        for shown in [false, true] {
            let h = render(
                WithDock,
                WithDockProps {
                    dir: dir.path().to_path_buf(),
                    shown,
                },
            );
            assert_eq!(tags(&h, "inspector").len(), 1);
            assert_eq!(tags(&h, "inspector-head").len(), 1);
            assert!(h.contains(t("inspector.activity")));
            assert!(
                !h.contains("dock-tabs") && !h.contains("dock-tab-files"),
                "no tab row"
            );
            assert!(
                !h.contains("data-role=\"files-dock\""),
                "the dock is not in the canvas"
            );
            assert!(!h.contains("role=\"tablist\"") || !h.contains("files-tabs"));
        }
    }

    #[test]
    fn g6b_u12_an_open_dock_takes_the_inspectors_place_under_1280() {
        let dir = canvas_dir();
        let slot = |shown: bool| {
            let h = render(
                WithDock,
                WithDockProps {
                    dir: dir.path().to_path_buf(),
                    shown,
                },
            );
            attr(tags(&h, "inspector-slot")[0], "class").to_owned()
        };
        assert_eq!(slot(true), "hidden xl:contents");
        assert_eq!(slot(false), "contents");
        // Without a dock around (a bare canvas) the column is as it was.
        let bare = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert_eq!(attr(tags(&bare, "inspector-slot")[0], "class"), "contents");
    }

    #[test]
    fn g6b_u15_an_old_view_json_that_says_files_still_opens_the_canvas() {
        let dir = canvas_dir();
        std::fs::create_dir_all(dir.path().join("state")).unwrap();
        std::fs::write(
            dir.path().join("state").join("view.json"),
            br#"{"pan_x":7.0,"pan_y":9.0,"zoom":2.0,"dock":"files","files_split":true}"#,
        )
        .unwrap();
        let h = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert_eq!(tags(&h, "block").len(), 2);
        assert_eq!(
            attr(tags(&h, "block")[0], "transform"),
            "translate(67.00 109.00) scale(2.000)"
        );
        assert_eq!(
            tags(&h, "inspector-head").len(),
            1,
            "the Inspector shows, not Files"
        );
        assert!(!h.contains("dock-tabs") && !h.contains("data-role=\"files-dock\""));
        // Moving the canvas still saves pan and zoom.
        save_view(dir.path(), View::new(Point::new(4.0, -6.0), 1.5));
        let read = settings::load_view(dir.path()).unwrap();
        assert_eq!((read.pan_x, read.pan_y, read.zoom), (4.0, -6.0, 1.5));
    }

    #[component]
    fn Stated(workflow: Workflow, states: Vec<BlockStatus>, movable: bool) -> Element {
        use_context_provider(|| BlockStates(Signal::new(states.clone())));
        rsx! { svg { {drawing(&workflow, View::default(), false, movable)} } }
    }

    /// The markup of block `id`'s card, up to the next card.
    fn card<'a>(h: &'a str, id: &str) -> &'a str {
        let from = h.find(&format!("data-block=\"{id}\"")).unwrap();
        let rest = &h[from + 1..];
        &h[from..from + 1 + rest.find("data-block=\"").unwrap_or(rest.len())]
    }

    fn three_states() -> (Workflow, Vec<BlockStatus>) {
        let wf = workflow(
            &[
                block_json("a", "process", "", 0.0, 0.0, &[], &[]),
                block_json("b", "process", "", 200.0, 0.0, &[], &[]),
                block_json("c", "process", "", 400.0, 0.0, &[], &[]),
            ],
            &[],
        );
        let status = |id: &str, state, queued| BlockStatus {
            id: id.into(),
            state,
            queued,
            inflight: 0,
        };
        let states = vec![
            status("a", BlockState::Running, 2),
            status("b", BlockState::PausedManual, 1),
            status(
                "c",
                BlockState::PausedError {
                    error: "hỏng".into(),
                },
                3,
            ),
        ];
        (wf, states)
    }

    #[test]
    fn v31_02_running_shows_no_chip_off_says_tat_an_error_is_red_with_its_queue() {
        let (workflow, states) = three_states();
        let h = render(
            Stated,
            StatedProps {
                workflow,
                states,
                movable: true,
            },
        );
        let a = card(&h, "a");
        assert!(!a.contains("block-chip"), "a running block has no chip");
        assert!(a.contains("data-failed=\"false\""));

        let b = card(&h, "b");
        assert!(b.contains("data-chip=\"off\"") && b.contains(&format!(">{}<", t("block.off"))));
        assert_eq!(t("block.off"), "Tắt");
        assert!(b.contains("data-failed=\"false\""));

        let c = card(&h, "c");
        assert!(c.contains("data-chip=\"error\""));
        assert!(c.contains(&format!("3 {}", t("status.waiting"))), "{c}");
        assert!(c.contains("data-failed=\"true\"") && c.contains("stroke:var(--err)"));
    }

    #[test]
    fn v31_01_the_switch_shows_on_only_while_the_block_runs() {
        let (workflow, states) = three_states();
        let h = render(
            Stated,
            StatedProps {
                workflow: workflow.clone(),
                states: states.clone(),
                movable: true,
            },
        );
        let checked = |h: &str, id: &str| {
            let s = card(h, id);
            let at = s.find("data-role=\"block-switch\"").unwrap();
            let open = &s[s[..at].rfind('<').unwrap()..at];
            (
                attr(open, "aria-checked") == "true",
                attr(open, "aria-disabled") == "true",
            )
        };
        assert!(
            tags(&h, "block-switch")
                .iter()
                .all(|s| attr(s, "role") == "switch")
        );
        assert!(checked(&h, "a").0);
        assert!(!checked(&h, "b").0 && !checked(&h, "c").0);

        // The switch flips through the canvas only, so a drawing alone cannot use it.
        assert!(checked(&h, "a").1);
    }

    #[test]
    fn block_switch_knob_is_white_and_inset_2px_on_both_sides() {
        let (workflow, states) = three_states();
        let h = render(
            Stated,
            StatedProps {
                workflow,
                states,
                movable: true,
            },
        );
        for (id, want_cx) in [("a", BLOCK_WIDTH - 20.0), ("b", BLOCK_WIDTH - 32.0)] {
            let s = card(&h, id);
            let at = s.find("data-role=\"block-switch\"").unwrap();
            let sw = &s[at..s[at..].find("</g>").unwrap() + at];
            assert!(sw.contains(&format!("cx=\"{want_cx}\"")), "{id}: {sw}");
            assert!(sw.contains("fill:white"), "{id}: {sw}");
        }
    }

    #[test]
    fn v31_01_the_canvas_draws_the_state_the_host_wrote() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("workflow.json"),
            serde_json_string(&two_blocks()),
        )
        .unwrap();
        let ctx = Context::new();
        let _regs = ahw_core::registry::register_builtins(&ctx).unwrap();
        let host = ahw_core::host::Host::new(dir.path(), ctx);
        assert_eq!(
            switch_block(&host, dir.path(), "b", false).unwrap(),
            BlockState::PausedManual
        );
        let h = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert!(card(&h, "b").contains("aria-checked=\"false\""));
        assert!(card(&h, "b").contains("data-chip=\"off\""));
        assert!(card(&h, "a").contains("aria-checked=\"true\""));
    }

    #[test]
    fn v26_02_renaming_calls_rename_block_and_the_code_stays() {
        let dir = tempfile::tempdir().unwrap();
        let wf = workflow(
            &[block_json("process-1", "process", "", 0.0, 0.0, &[], &[])],
            &[],
        );
        std::fs::write(dir.path().join("workflow.json"), serde_json_string(&wf)).unwrap();

        let renamed = edit(
            dir.path(),
            Context::new(),
            Command::RenameBlock {
                id: "process-1".into(),
                title: "Gộp ảnh".into(),
            },
            true,
        )
        .unwrap();
        assert_eq!(
            (
                renamed.blocks[0].id.as_str(),
                renamed.blocks[0].title.as_str()
            ),
            ("process-1", "Gộp ảnh")
        );
        // Written to the workflow file, not only returned.
        let on_disk = catalog::open(dir.path()).unwrap();
        assert_eq!(on_disk.blocks[0].title, "Gộp ảnh");
        assert_eq!(on_disk.blocks[0].id, "process-1");
    }

    #[test]
    fn v37_04_pan_and_zoom_come_back_per_workflow() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let va = View::new(Point::new(-40.0, 25.5), 0.5);
        let vb = View::new(Point::new(300.0, -12.0), 2.5);
        save_view(a.path(), va);
        save_view(b.path(), vb);
        assert_eq!(saved_view(a.path()), va);
        assert_eq!(saved_view(b.path()), vb);
        assert_eq!(
            saved_view(tempfile::tempdir().unwrap().path()),
            View::default()
        );
        assert!(
            !a.path().join("workflow.json").exists(),
            "the view never touches workflow.json"
        );
    }

    fn serde_json_string(wf: &Workflow) -> String {
        // The file only has to read back, so the test writes the minimal JSON by hand.
        let blocks: Vec<_> = wf
            .blocks
            .iter()
            .map(|b| {
                let ports = |p: &[Port]| p.iter().map(|p| format!(r#"{{"name":"{}","type":"{}"}}"#, p.name, p.port_type)).collect::<Vec<_>>().join(",");
                format!(
                    r#"{{"id":"{}","kind":"{}","title":"{}","position":{{"x":{},"y":{}}},"inputs":[{}],"outputs":[{}]}}"#,
                    b.id, b.kind, b.title, b.position.x, b.position.y, ports(&b.inputs), ports(&b.outputs)
                )
            })
            .collect();
        let wires: Vec<_> = wf
            .wires
            .iter()
            .map(|w| format!(r#"{{"from":"{}","to":"{}"}}"#, w.from, w.to))
            .collect();
        format!(
            r#"{{"schema_version":1,"blocks":[{}],"wires":[{}]}}"#,
            blocks.join(","),
            wires.join(",")
        )
    }

    #[test]
    fn v30_03_a_view_only_canvas_applies_no_edit() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workflow.json");
        std::fs::write(&file, serde_json_string(&two_blocks())).unwrap();
        let before = std::fs::read(&file).unwrap();
        let ctx = Context::new();
        let _regs = ahw_core::registry::register_builtins(&ctx).unwrap();
        let add = || {
            drop_command(
                "process",
                Point::new(5.0, 5.0),
                (100.0, 100.0),
                View::default(),
            )
            .unwrap()
        };

        let refused = edit(dir.path(), ctx.clone(), add(), false);
        assert_eq!(refused.unwrap_err(), t("engine.elsewhere"));
        assert_eq!(
            std::fs::read(&file).unwrap(),
            before,
            "workflow.json untouched"
        );

        let added = edit(dir.path(), ctx, add(), true).unwrap();
        assert_eq!(
            added.blocks.len(),
            3,
            "the same edit goes through when editable"
        );
    }

    /// `a` feeds `b`; `c` takes json and an image and gives json back.
    fn wiring_blocks() -> Workflow {
        workflow(
            &[
                block_json(
                    "a",
                    "manual_input",
                    "",
                    0.0,
                    0.0,
                    &[],
                    &["text:json", "file:file"],
                ),
                block_json("b", "process", "", 300.0, 0.0, &["in:json"], &["out:json"]),
                block_json(
                    "c",
                    "process",
                    "",
                    600.0,
                    0.0,
                    &["in:json", "img:image"],
                    &["out:json"],
                ),
            ],
            &[("a.text".into(), "b.in".into())],
        )
    }

    fn on_disk(wf: &Workflow) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workflow.json");
        std::fs::write(&file, serde_json_string(wf)).unwrap();
        (dir, file)
    }

    fn wire_from(port: &str, ty: &str, wf: &Workflow) -> WireDrag {
        let start = endpoint(wf, port, Side::Output).unwrap();
        WireDrag {
            line: BlockDrag::new(port.into(), start, Point::new(100.0, 100.0)),
            ty: ty.into(),
            to: None,
        }
    }

    /// The drawing while `drag` is drawn and `chosen` is the selected wire.
    #[component]
    fn Wired(
        workflow: Workflow,
        drag: Option<WireDrag>,
        chosen: Option<(String, String)>,
    ) -> Element {
        use_context_provider(|| Wiring(Signal::new(drag)));
        use_context_provider(|| ChosenWire(Signal::new(chosen)));
        rsx! { svg { {drawing(&workflow, View::default(), false, true)} } }
    }

    fn wired(wf: &Workflow, drag: Option<WireDrag>, chosen: Option<(&str, &str)>) -> String {
        render(
            Wired,
            WiredProps {
                workflow: wf.clone(),
                drag,
                chosen: chosen.map(|(f, t)| (f.to_owned(), t.to_owned())),
            },
        )
    }

    /// `data-valid` of each port, by `<block>.<port>`.
    fn port_valid(h: &str) -> HashMap<String, String> {
        tags(h, "port")
            .into_iter()
            .map(|p| {
                (
                    attr(p, "data-port").to_owned(),
                    attr(p, "data-valid").to_owned(),
                )
            })
            .collect()
    }

    #[test]
    fn v23_01_a_wire_follows_the_pointer_and_a_drop_on_a_valid_input_connects() {
        let wf = wiring_blocks();
        let mut drag = wire_from("a.text", "json", &wf);
        let start = drag.line.start;
        drag.line.now = Point::new(140.0, 120.0);
        let h = wired(&wf, Some(drag.clone()), None);
        let draft = tags(&h, "wire-draft");
        assert_eq!(draft.len(), 1, "a temporary wire is drawn");
        assert_eq!(
            attr(draft[0], "d"),
            curve_d(
                start,
                Point::new(start.x + 40.0, start.y + 20.0),
                View::default()
            ),
            "it runs from the port to the pointer"
        );
        assert!(attr(draft[0], "style").contains("pointer-events:none"));
        assert!(tags(&wired(&wf, None, None), "wire-draft").is_empty());

        drag.to = Some("c.in".into());
        let mut drag = Some(drag);
        let cmd = wire_drop(&mut drag).unwrap();
        assert_eq!(
            cmd,
            Command::Connect {
                from: "a.text".into(),
                to: "c.in".into()
            }
        );
        assert_eq!(drag, None);

        let (dir, _) = on_disk(&wf);
        let wired = edit(dir.path(), Context::new(), cmd, true).unwrap();
        assert_eq!(wired.wires.len(), 2);
        let saved = catalog::open(dir.path()).unwrap();
        assert!(
            saved
                .wires
                .iter()
                .any(|w| w.from == "a.text" && w.to == "c.in")
        );
    }

    #[test]
    fn v23_02_inputs_the_type_cannot_feed_are_dimmed_and_a_drop_there_says_why() {
        let wf = wiring_blocks();
        let ports = port_valid(&wired(&wf, Some(wire_from("a.file", "file", &wf)), None));
        assert_eq!(ports["c.img"], "false", "a file is not an image");
        assert_eq!(ports["c.in"], "false");
        assert_eq!(ports["a.file"], "true", "outputs are never dimmed");
        let ports = port_valid(&wired(&wf, Some(wire_from("a.text", "json", &wf)), None));
        assert_eq!(ports["c.in"], "true");
        assert_eq!(ports["c.img"], "false");
        assert!(
            port_valid(&wired(&wf, None, None))
                .values()
                .all(|v| v == "true"),
            "nothing is dimmed when no wire is drawn"
        );

        let (dir, file) = on_disk(&wf);
        let before = std::fs::read(&file).unwrap();
        let why = edit(
            dir.path(),
            Context::new(),
            Command::Connect {
                from: "a.file".into(),
                to: "c.img".into(),
            },
            true,
        )
        .unwrap_err();
        assert_eq!(why, "file không nối được vào ảnh.");
        assert_eq!(std::fs::read(&file).unwrap(), before, "not connected");
    }

    #[test]
    fn v23_03_a_drop_that_makes_a_loop_names_the_blocks_and_does_not_connect() {
        let mut wf = wiring_blocks();
        wf.wires.push(Wire {
            from: "b.out".into(),
            to: "c.in".into(),
            color: String::new(),
        });
        let (dir, file) = on_disk(&wf);
        let before = std::fs::read(&file).unwrap();
        let why = edit(
            dir.path(),
            Context::new(),
            Command::Connect {
                from: "c.out".into(),
                to: "b.in".into(),
            },
            true,
        )
        .unwrap_err();
        let prefix = t("wire.cycle").replace("{blocks}.", "");
        let blocks = why
            .strip_prefix(&prefix)
            .and_then(|r| r.strip_suffix('.'))
            .unwrap_or_else(|| panic!("not a loop reason: {why}"));
        let mut blocks: Vec<_> = blocks.split(", ").collect();
        blocks.sort_unstable();
        assert_eq!(blocks, ["b", "c"]);
        assert_eq!(std::fs::read(&file).unwrap(), before, "not connected");
    }

    #[test]
    fn v23_04_a_release_away_from_any_port_cancels() {
        let wf = wiring_blocks();
        let mut drag = Some(wire_from("a.text", "json", &wf));
        assert_eq!(wire_drop(&mut drag), None, "no command");
        assert_eq!(drag, None, "and the temporary wire is gone");
        assert!(tags(&wired(&wf, drag, None), "wire-draft").is_empty());
    }

    #[component]
    fn Tools(wire: Wire) -> Element {
        wire_tools(&wire, Callback::new(|_: (Command, &'static str)| {}))
    }

    #[test]
    fn v23_05_a_chosen_wire_can_be_disconnected_or_given_a_palette_colour() {
        let wf = wiring_blocks();
        let h = wired(&wf, None, Some(("a.text", "b.in")));
        let wire = tags(&h, "wire");
        assert_eq!(
            attr(wire[0], "data-selected"),
            "true",
            "the chosen wire is marked"
        );
        assert_eq!(tags(&h, "wire-hit").len(), 1, "with a wide area to press");

        let mut w = wf.wires[0].clone();
        w.color = WIRE_COLORS[2].0.into();
        let h = render(Tools, ToolsProps { wire: w });
        let swatches = tags(&h, "wire-color");
        let colors: Vec<_> = swatches.iter().map(|s| attr(s, "data-color")).collect();
        assert_eq!(colors, WIRE_COLORS.map(|(c, _)| c), "the palette, in order");
        assert!(swatches.iter().all(|s| !attr(s, "aria-label").is_empty()));
        let pressed: Vec<_> = swatches
            .iter()
            .filter(|s| attr(s, "aria-pressed") == "true")
            .map(|s| attr(s, "data-color"))
            .collect();
        assert_eq!(pressed, [WIRE_COLORS[2].0]);
        assert_eq!(tags(&h, "wire-delete").len(), 1);
        for (_, key) in WIRE_COLORS {
            assert_ne!(t(key), key, "colour {key} has a name");
        }

        let (dir, _) = on_disk(&wf);
        let color = WIRE_COLORS[3].0.to_owned();
        let painted = edit(
            dir.path(),
            Context::new(),
            Command::SetWireColor {
                from: "a.text".into(),
                to: "b.in".into(),
                color: color.clone(),
            },
            true,
        )
        .unwrap();
        assert_eq!(painted.wires[0].color, color);
        assert_eq!(catalog::open(dir.path()).unwrap().wires[0].color, color);

        let gone = edit(
            dir.path(),
            Context::new(),
            Command::Disconnect {
                from: "a.text".into(),
                to: "b.in".into(),
            },
            true,
        )
        .unwrap();
        assert!(gone.wires.is_empty());
        assert!(catalog::open(dir.path()).unwrap().wires.is_empty());
    }

    // QA (issue #76): edges of V23 the builder's tests do not reach.
    #[test]
    fn qa_v23_03_a_wire_from_a_block_back_into_itself_is_a_loop_naming_that_block() {
        let wf = wiring_blocks();
        let (dir, file) = on_disk(&wf);
        let before = std::fs::read(&file).unwrap();
        let why = edit(
            dir.path(),
            Context::new(),
            Command::Connect {
                from: "b.out".into(),
                to: "b.in".into(),
            },
            true,
        )
        .unwrap_err();
        assert_eq!(why, t("wire.cycle").replace("{blocks}", "b"));
        assert_eq!(std::fs::read(&file).unwrap(), before, "not connected");
    }

    #[test]
    fn qa_v23_01_dropping_the_same_wire_again_adds_no_second_wire() {
        let wf = wiring_blocks();
        let (dir, file) = on_disk(&wf);
        let before = std::fs::read(&file).unwrap();
        let mut drag = wire_from("a.text", "json", &wf);
        drag.to = Some("b.in".into());
        let cmd = wire_drop(&mut Some(drag)).unwrap();
        assert!(edit(dir.path(), Context::new(), cmd, true).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), before, "still one wire");
    }

    #[test]
    fn qa_v23_a_canvas_locked_elsewhere_refuses_every_wire_edit() {
        let wf = wiring_blocks();
        let (dir, file) = on_disk(&wf);
        let before = std::fs::read(&file).unwrap();
        for cmd in [
            Command::Connect {
                from: "a.text".into(),
                to: "c.in".into(),
            },
            Command::Disconnect {
                from: "a.text".into(),
                to: "b.in".into(),
            },
            Command::SetWireColor {
                from: "a.text".into(),
                to: "b.in".into(),
                color: WIRE_COLORS[1].0.into(),
            },
        ] {
            assert_eq!(
                edit(dir.path(), Context::new(), cmd, false).unwrap_err(),
                t("engine.elsewhere")
            );
        }
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    // QA (issue #75): edges of V22-02 the builder's tests do not reach.
    #[test]
    fn qa_v22_02_a_jiggle_that_snaps_back_to_the_same_cell_writes_nothing() {
        let mut drag = Some(BlockDrag::new(
            "a".into(),
            Point::new(30.0, 50.0),
            Point::new(0.0, 0.0),
        ));
        drag_step(&mut drag, DragInput::To(Point::new(4.0, -4.0)), 1.0);
        assert_eq!(drag_step(&mut drag, DragInput::Release, 1.0), None);
    }

    #[test]
    fn qa_v22_02_zoomed_out_the_block_moves_further_than_the_pointer() {
        let mut drag = Some(BlockDrag::new(
            "a".into(),
            Point::new(30.0, 50.0),
            Point::new(0.0, 0.0),
        ));
        drag_step(&mut drag, DragInput::To(Point::new(12.0, -11.0)), 0.5);
        assert_eq!(
            drag_step(&mut drag, DragInput::Release, 0.5),
            Some(Command::MoveBlock {
                id: "a".into(),
                position: Position { x: 50.0, y: 30.0 },
            }),
            "30 + 12 / 0.5 = 54 snaps to 50; 50 - 11 / 0.5 = 28 snaps to 30"
        );
    }

    #[component]
    fn Buttons(can_undo: bool, can_redo: bool) -> Element {
        history_buttons(can_undo, can_redo, Callback::new(|_| {}))
    }

    fn buttons(can_undo: bool, can_redo: bool) -> String {
        render(Buttons, ButtonsProps { can_undo, can_redo })
    }

    fn renamed(id: &str, title: &str) -> Command {
        Command::RenameBlock {
            id: id.into(),
            title: title.into(),
        }
    }

    #[test]
    fn v36_01_ctrl_z_and_ctrl_y_step_the_history_and_do_nothing_at_the_end() {
        let ch = |c: &str| Key::Character(c.into());
        assert_eq!(history_key(&ch("z"), Modifiers::CONTROL), Some(false));
        assert_eq!(history_key(&ch("y"), Modifiers::CONTROL), Some(true));
        assert_eq!(history_key(&ch("Z"), Modifiers::CONTROL), Some(false));
        assert_eq!(history_key(&ch("z"), Modifiers::empty()), None);
        assert_eq!(
            history_key(&ch("z"), Modifiers::CONTROL | Modifiers::ALT),
            None
        );
        assert_eq!(history_key(&ch("x"), Modifiers::CONTROL), None);

        let (dir, file) = on_disk(&two_blocks());
        let mut slot = None;
        let ctx = Context::new();
        let step = |slot: &mut Option<Editor>, redo| {
            history_step(slot, dir.path(), ctx.clone(), true, redo)
        };
        assert!(step(&mut slot, false).is_none(), "nothing to undo yet");
        assert!(step(&mut slot, true).is_none(), "nothing to redo yet");
        let before = std::fs::read(&file).unwrap();

        edit_in(
            &mut slot,
            dir.path(),
            ctx.clone(),
            renamed("a", "Mới"),
            true,
        )
        .unwrap();
        assert!(can_step(slot.as_ref(), false) && !can_step(slot.as_ref(), true));
        let undone = step(&mut slot, false).unwrap().unwrap();
        assert_eq!(undone.blocks[0].title, "Nhập đơn");
        assert!(!can_step(slot.as_ref(), false) && can_step(slot.as_ref(), true));
        let after_undo = std::fs::read(&file).unwrap();
        assert!(
            step(&mut slot, false).is_none(),
            "the key does nothing at the end"
        );
        assert_eq!(std::fs::read(&file).unwrap(), after_undo, "no write");
        assert_ne!(after_undo, before, "undo is a new revision");

        let redone = step(&mut slot, true).unwrap().unwrap();
        assert_eq!(redone.blocks[0].title, "Mới");
        assert!(step(&mut slot, true).is_none());

        let off = |h: &str, role: &str| tags(h, role)[0].contains(" disabled=");
        let h = buttons(false, false);
        assert!(off(&h, "undo") && off(&h, "redo"), "both dimmed: {h}");
        let h = buttons(true, false);
        assert!(!off(&h, "undo") && off(&h, "redo"));
        assert_eq!(attr(tags(&h, "undo")[0], "aria-keyshortcuts"), "Control+Z");
        assert_eq!(attr(tags(&h, "redo")[0], "aria-keyshortcuts"), "Control+Y");

        // A fresh canvas has nothing to undo: both buttons are off.
        let canvas = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert!(off(&canvas, "undo") && off(&canvas, "redo"));
    }

    #[test]
    fn v36_02_a_blocked_undo_says_why_and_changes_nothing() {
        let (dir, file) = on_disk(&two_blocks());
        let ctx = Context::new();
        let _regs = ahw_core::registry::register_builtins(&ctx).unwrap();
        let mut slot = None;
        let add = drop_command(
            "process",
            Point::new(5.0, 5.0),
            (100.0, 100.0),
            View::default(),
        )
        .unwrap();
        let added = edit_in(&mut slot, dir.path(), ctx.clone(), add, true).unwrap();
        let new = (added.blocks.iter())
            .find(|b| b.id != "a" && b.id != "b")
            .unwrap()
            .id
            .clone();
        ahw_core::store::Queue::open(dir.path(), &new)
            .unwrap()
            .push("job-1", b"{}")
            .unwrap();
        let before = std::fs::read(&file).unwrap();

        let why = history_step(&mut slot, dir.path(), ctx, true, false)
            .unwrap()
            .unwrap_err();
        assert_eq!(
            why,
            format!(
                "{} {}",
                t("canvas.undo_error"),
                t("canvas.jobs_pending")
                    .replace("{blocks}", &new)
                    .replace("{jobs}", "1")
            )
        );
        assert_eq!(std::fs::read(&file).unwrap(), before, "the block stays");
        assert!(
            can_step(slot.as_ref(), false),
            "the step can be tried again"
        );
    }

    #[test]
    fn v36_03_the_shortcuts_live_on_the_canvas_not_around_the_inspector_text_boxes() {
        let (dir, _file) = on_disk(&two_blocks());
        let h = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        // The canvas element (the one with the key handler) closes before the Inspector starts.
        let start = h.find(r#"data-role="canvas""#).unwrap();
        let start = h[..start].rfind("<div").unwrap();
        let (mut depth, mut at) = (0usize, start);
        let end = loop {
            let open = h[at..].find("<div").map(|i| at + i);
            let close = h[at..].find("</div>").map(|i| at + i).unwrap();
            match open {
                Some(o) if o < close => {
                    depth += 1;
                    at = o + 4;
                }
                _ => {
                    depth -= 1;
                    at = close + 6;
                    if depth == 0 {
                        break at;
                    }
                }
            }
        };
        let canvas = &h[start..end];
        assert!(!canvas.contains(r#"data-role="inspector""#), "{canvas}");
        assert!(!canvas.contains("<input") && !canvas.contains("<textarea"));
        assert!(h[end..].contains(r#"data-role="inspector""#));
    }

    #[test]
    fn the_canvas_text_is_not_selectable_but_the_rule_comes_with_the_app_css() {
        let (dir, _file) = on_disk(&two_blocks());
        let h = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        let at = h.find(r#"data-role="canvas""#).unwrap();
        let tag = &h[h[..at].rfind("<div").unwrap()..at];
        assert!(tag.contains("select-none"), "{tag}");
        let css = include_str!("../../assets/app.css");
        assert!(css.contains(
            ".select-none{-webkit-user-select:none;-moz-user-select:none;user-select:none}"
        ));
    }

    #[test]
    fn a_rename_from_the_sidebar_survives_undo_and_later_edits() {
        let (dir, _file) = on_disk(&two_blocks());
        let ctx = Context::new();
        let mut slot = None;
        edit_in(
            &mut slot,
            dir.path(),
            ctx.clone(),
            renamed("a", "Mới"),
            true,
        )
        .unwrap();
        catalog::rename(dir.path(), "Tên mới").unwrap();

        let wf = history_step(&mut slot, dir.path(), ctx.clone(), true, false)
            .unwrap()
            .unwrap();
        assert_eq!(wf.name, "Tên mới", "the canvas shows the renamed file");
        assert_eq!(catalog::open(dir.path()).unwrap().name, "Tên mới");

        edit_in(
            &mut slot,
            dir.path(),
            ctx,
            Command::RemoveBlock { id: "b".into() },
            true,
        )
        .unwrap();
        assert_eq!(catalog::open(dir.path()).unwrap().name, "Tên mới");
    }

    #[component]
    fn Shown(block: Block) -> Element {
        rsx! { Inspector { dir: PathBuf::new(), block: Some(block), width: 320, on_width: |_| {}, on_rename: |_| {} } }
    }

    #[test]
    fn v36_04_after_undo_the_canvas_and_inspector_match_the_workflow() {
        let (dir, _file) = on_disk(&two_blocks());
        let ctx = Context::new();
        let mut slot = None;
        edit_in(
            &mut slot,
            dir.path(),
            ctx.clone(),
            renamed("a", "Mới"),
            true,
        )
        .unwrap();
        edit_in(
            &mut slot,
            dir.path(),
            ctx.clone(),
            Command::RemoveBlock { id: "b".into() },
            true,
        )
        .unwrap();
        history_step(&mut slot, dir.path(), ctx.clone(), true, false)
            .unwrap()
            .unwrap();
        let wf = history_step(&mut slot, dir.path(), ctx, true, false)
            .unwrap()
            .unwrap();
        let disk = catalog::open(dir.path()).unwrap();
        assert_eq!(wf, disk, "what the canvas holds is the saved workflow");
        assert_eq!(wf.blocks.len(), 2);
        assert_eq!(wf.wires.len(), 1, "the wire came back with the block");

        let canvas = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert_eq!(tags(&canvas, "block").len(), 2);
        assert!(attr(tags(&canvas, "block")[0], "aria-label").contains("Nhập đơn"));
        let inspector = render(
            Shown,
            ShownProps {
                block: wf.blocks[0].clone(),
            },
        );
        assert_eq!(
            attr(tags(&inspector, "inspector-title")[0], "value"),
            "Nhập đơn"
        );
    }

    // V24: the canvas by keyboard.

    #[test]
    fn v24_01_tab_walks_the_blocks_in_reading_order() {
        let at = |id: &str, x: f64, y: f64| block_json(id, "process", "", x, y, &[], &[]);
        // `r` sits a little lower than `p` and `q` but in the same row; `s` is a row below.
        let wf = workflow(
            &[
                at("q", 600.0, 0.0),
                at("s", 0.0, 200.0),
                at("r", 0.0, 10.0),
                at("p", 300.0, 0.0),
            ],
            &[],
        );
        assert_eq!(reading_order(&wf), ["r", "p", "q", "s"]);
        let mut seen = vec![];
        let mut cur = None;
        while let Some(next) = tab_block(&wf, cur.as_deref(), false) {
            seen.push(next.clone());
            cur = Some(next);
        }
        assert_eq!(
            seen,
            ["r", "p", "q", "s"],
            "then the focus leaves the canvas"
        );
        assert_eq!(
            tab_block(&wf, None, true).as_deref(),
            Some("s"),
            "Shift + Tab from the end"
        );
        assert_eq!(tab_block(&wf, Some("p"), true).as_deref(), Some("r"));
        assert_eq!(tab_block(&wf, Some("r"), true), None);
        assert_eq!(tab_block(&workflow(&[], &[]), None, false), None);
    }

    #[test]
    fn v24_02_arrows_move_10px_or_50px_with_shift_one_command_per_press() {
        let wf = two_blocks();
        let to = |x: f64, y: f64| {
            Some(Command::MoveBlock {
                id: "a".into(),
                position: Position { x, y },
            })
        };
        assert_eq!(nudge(&wf, "a", &Key::ArrowRight, false), to(40.0, 50.0));
        assert_eq!(nudge(&wf, "a", &Key::ArrowLeft, false), to(20.0, 50.0));
        assert_eq!(nudge(&wf, "a", &Key::ArrowUp, false), to(30.0, 40.0));
        assert_eq!(nudge(&wf, "a", &Key::ArrowDown, false), to(30.0, 60.0));
        assert_eq!(nudge(&wf, "a", &Key::ArrowRight, true), to(80.0, 50.0));
        assert_eq!(nudge(&wf, "a", &Key::ArrowUp, true), to(30.0, 0.0));
        assert_eq!(nudge(&wf, "a", &Key::Enter, false), None);
        assert_eq!(nudge(&wf, "gone", &Key::ArrowUp, false), None);

        let (dir, _) = on_disk(&wf);
        let start = catalog::open(dir.path()).unwrap().revision;
        let mut now = wf;
        for press in 1..=3 {
            let cmd = nudge(&now, "a", &Key::ArrowRight, press == 3).unwrap();
            now = edit(dir.path(), Context::new(), cmd, true).unwrap();
            assert_eq!(
                catalog::open(dir.path()).unwrap().revision,
                start + press,
                "one write per press"
            );
        }
        assert_eq!(now.blocks[0].position.x, 30.0 + 10.0 + 10.0 + 50.0);
    }

    fn key_wired(wf: &Workflow, state: Option<KeyWire>) -> String {
        render(
            KeyWired,
            KeyWiredProps {
                workflow: wf.clone(),
                state,
            },
        )
    }

    #[component]
    fn KeyWired(workflow: Workflow, state: Option<KeyWire>) -> Element {
        use_context_provider(|| KeyWiring(Signal::new(state)));
        rsx! { svg { {drawing(&workflow, View::default(), false, true)} } }
    }

    fn focused(h: &str) -> Vec<String> {
        // The focus mark is drawn just before the port it circles.
        tags(h, "port-focus")
            .iter()
            .map(|mark| {
                let after = &h[h.find(mark).unwrap()..];
                attr(tags(after, "port")[0], "data-port").to_owned()
            })
            .collect()
    }

    #[test]
    fn v24_03_enter_starts_at_an_output_steps_through_valid_inputs_and_connects() {
        let wf = wiring_blocks();
        assert_eq!(wire_key(&Key::Enter, false), Some(WireKey::Enter));
        assert_eq!(wire_key(&Key::Escape, false), Some(WireKey::Cancel));
        assert_eq!(wire_key(&Key::Tab, false), Some(WireKey::Next));
        assert_eq!(wire_key(&Key::Tab, true), Some(WireKey::Prev));
        assert_eq!(wire_key(&Key::ArrowDown, false), Some(WireKey::Next));
        assert_eq!(wire_key(&Key::ArrowRight, false), Some(WireKey::Next));
        assert_eq!(wire_key(&Key::ArrowUp, false), Some(WireKey::Prev));
        assert_eq!(wire_key(&Key::ArrowLeft, false), Some(WireKey::Prev));
        assert_eq!(wire_key(&Key::Delete, false), Some(WireKey::Cancel));
        assert_eq!(wire_key(&Key::Character("a".into()), false), None);

        let mut state = None;
        let press = |state: &mut Option<KeyWire>, k| key_wire(&wf, state, Some("a"), k);
        assert_eq!(press(&mut state, WireKey::Enter), None);
        assert_eq!(
            state,
            Some(KeyWire::From {
                block: "a".into(),
                at: 0
            })
        );
        assert_eq!(focused(&key_wired(&wf, state.clone())), ["a.text"]);
        press(&mut state, WireKey::Next);
        assert_eq!(focused(&key_wired(&wf, state.clone())), ["a.file"]);
        press(&mut state, WireKey::Next);
        assert_eq!(
            focused(&key_wired(&wf, state.clone())),
            ["a.text"],
            "it wraps"
        );
        press(&mut state, WireKey::Prev);
        assert_eq!(
            focused(&key_wired(&wf, state.clone())),
            ["a.file"],
            "back wraps too"
        );
        press(&mut state, WireKey::Prev);
        assert_eq!(focused(&key_wired(&wf, state.clone())), ["a.text"]);

        // Enter on the output: only inputs its type can feed, never its own block.
        assert_eq!(press(&mut state, WireKey::Enter), None);
        let Some(KeyWire::To { from, targets, .. }) = state.clone() else {
            panic!("not choosing an input: {state:?}");
        };
        assert_eq!(from, "a.text");
        assert_eq!(targets, ["b.in", "c.in"]);
        let h = key_wired(&wf, state.clone());
        assert_eq!(focused(&h), ["b.in"]);
        let valid = port_valid(&h);
        assert_eq!(valid["c.img"], "false", "an image input is dimmed");
        assert_eq!(valid["c.in"], "true");
        assert_eq!(
            tags(&h, "wire-draft").len(),
            1,
            "a temporary wire shows the choice"
        );
        press(&mut state, WireKey::Next);
        assert_eq!(focused(&key_wired(&wf, state.clone())), ["c.in"]);
        press(&mut state, WireKey::Prev);
        assert_eq!(focused(&key_wired(&wf, state.clone())), ["b.in"]);
        press(&mut state, WireKey::Prev);
        assert_eq!(
            focused(&key_wired(&wf, state.clone())),
            ["c.in"],
            "back wraps at the inputs"
        );

        assert_eq!(
            press(&mut state, WireKey::Enter),
            Some(Command::Connect {
                from: "a.text".into(),
                to: "c.in".into()
            })
        );
        assert_eq!(state, None);
        assert!(tags(&key_wired(&wf, None), "wire-draft").is_empty());

        // Esc or Delete at either step drops it and sends nothing; Delete removes no block.
        for (steps, key) in [1, 2]
            .into_iter()
            .flat_map(|s| [(s, Key::Escape), (s, Key::Delete)])
        {
            let mut state = None;
            for _ in 0..steps {
                press(&mut state, WireKey::Enter);
            }
            assert!(state.is_some());
            let k = wire_key(&key, false).unwrap();
            assert_eq!(press(&mut state, k), None, "{key:?}");
            assert_eq!(state, None);
        }
        // Nothing selected, or a block with no output: Enter starts nothing.
        let mut none = None;
        assert_eq!(key_wire(&wf, &mut none, None, WireKey::Enter), None);
        let lone = workflow(
            &[block_json("x", "process", "", 0.0, 0.0, &["in:json"], &[])],
            &[],
        );
        assert_eq!(key_wire(&lone, &mut none, Some("x"), WireKey::Enter), None);
        assert_eq!(none, None);
    }

    #[test]
    fn v24_04_delete_removes_the_chosen_wire_or_block_like_the_mouse() {
        assert_eq!(delete_command(None, None), None);
        assert_eq!(
            delete_command(Some("a".into()), None),
            Some(Command::RemoveBlock { id: "a".into() }),
            "what the Inspector's delete button sends"
        );
        assert_eq!(
            delete_command(None, Some(("a.text".into(), "b.in".into()))),
            Some(Command::Disconnect {
                from: "a.text".into(),
                to: "b.in".into()
            }),
            "what the wire's delete button sends"
        );

        let wf = wiring_blocks();
        let (dir, _) = on_disk(&wf);
        let cmd = delete_command(None, Some(("a.text".into(), "b.in".into()))).unwrap();
        assert!(
            edit(dir.path(), Context::new(), cmd, true)
                .unwrap()
                .wires
                .is_empty()
        );
        let cmd = delete_command(Some("c".into()), None).unwrap();
        let left = edit(dir.path(), Context::new(), cmd, true).unwrap();
        assert!(left.blocks.iter().all(|b| b.id != "c"));
    }

    fn positions(wf: &Workflow) -> Vec<(f64, f64)> {
        wf.blocks
            .iter()
            .map(|b| (b.position.x, b.position.y))
            .collect()
    }

    #[test]
    fn v25_01_tidy_is_one_undo_step_and_undo_puts_every_block_back() {
        // Off the grid, and `b` sits on top of `a`.
        let messy = workflow(
            &[
                block_json("a", "process", "", 13.0, 27.0, &["in:json"], &["out:json"]),
                block_json("b", "process", "", 21.0, 33.0, &["in:json"], &["out:json"]),
                block_json("c", "process", "", 404.0, 6.0, &["in:json"], &["out:json"]),
            ],
            &[],
        );
        let (dir, file) = on_disk(&messy);
        let before = catalog::open(dir.path()).unwrap();
        let ctx = Context::new();
        let mut slot = None;

        let tidied = tidy_step(&mut slot, dir.path(), ctx.clone(), true)
            .unwrap()
            .unwrap();
        for (x, y) in positions(&tidied) {
            assert!(x % GRID == 0.0 && y % GRID == 0.0, "on the grid: {x},{y}");
        }
        assert_ne!(positions(&tidied), positions(&before));
        assert_eq!(catalog::open(dir.path()).unwrap(), tidied, "saved");
        assert!(
            tidy_step(&mut slot, dir.path(), ctx.clone(), true).is_none(),
            "a second press has nothing to move and adds no step"
        );

        let undone = history_step(&mut slot, dir.path(), ctx.clone(), true, false)
            .unwrap()
            .unwrap();
        assert_eq!(positions(&undone), positions(&before), "one undo, all back");
        assert!(!can_step(slot.as_ref(), false), "it was exactly one step");
        assert_eq!(
            positions(&catalog::open(dir.path()).unwrap()),
            positions(&before)
        );

        // A view-only canvas tidies nothing.
        let held = std::fs::read(&file).unwrap();
        let refused = tidy_step(&mut None, dir.path(), ctx, false).unwrap();
        assert!(refused.unwrap_err().starts_with(t("canvas.tidy_error")));
        assert_eq!(std::fs::read(&file).unwrap(), held);

        let canvas = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert!(canvas.contains(t("canvas.tidy")));
        assert!(!tags(&canvas, "tidy")[0].contains(" disabled="));
    }

    #[test]
    fn v25_02_hiding_the_inspector_flips_the_button_and_is_kept_per_workflow() {
        let (a, _) = on_disk(&two_blocks());
        let (b, _) = on_disk(&two_blocks());
        let open = |dir: &Path| {
            render(
                Open,
                OpenProps {
                    dir: dir.to_path_buf(),
                    grid: false,
                    editable: true,
                },
            )
        };
        let toggle = |h: &str| {
            let tag = tags(h, "toggle-inspector")[0];
            let at = h.find(tag).unwrap();
            let label = &h[at + tag.len() + 1..];
            (
                attr(tag, "aria-pressed").to_owned(),
                label[..label.find('<').unwrap()].to_owned(),
            )
        };

        let shown = open(a.path());
        assert!(!tags(&shown, "inspector").is_empty());
        assert_eq!(
            toggle(&shown),
            ("true".into(), t("canvas.hide_inspector").into())
        );

        let hidden = settings::Panels {
            inspector_hidden: true,
        };
        settings::save_panels(a.path(), &hidden).unwrap();
        assert_eq!(settings::load_panels(a.path()).unwrap(), hidden);
        let gone = open(a.path());
        assert!(tags(&gone, "inspector").is_empty(), "{gone}");
        assert_eq!(
            toggle(&gone),
            ("false".into(), t("canvas.show_inspector").into())
        );

        // The other workflow keeps its own state.
        assert!(!tags(&open(b.path()), "inspector").is_empty());
        assert!(
            !a.path().join("state").join("revisions").exists(),
            "hiding is not an edit"
        );
    }

    // G2c step 4 (W-06 to W-10): wires and ports as the prototype draws them.

    fn flow_workflow() -> Workflow {
        let mut blocks = vec![block_json("a", "process", "", 0.0, 0.0, &[], &["o:json"])];
        blocks.extend((0..10).map(|i| {
            block_json(
                &format!("t{i}"),
                "process",
                "",
                500.0,
                f64::from(i) * 150.0,
                &["in:json"],
                &[],
            )
        }));
        let wires: Vec<_> = (0..10)
            .map(|i| ("a.o".to_owned(), format!("t{i}.in")))
            .collect();
        let mut wf = workflow(&blocks, &wires);
        wf.wires[3].color = "#123456".into();
        wf
    }

    #[test]
    fn w06_wires_take_the_flow_colours_in_turn_unless_they_have_their_own() {
        // The table is the prototype's own.
        let proto = include_str!("../../../../docs/prototype/ohta_teams_rust_preview.html");
        let line = proto
            .lines()
            .find(|l| l.contains("const FLOW_COLORS"))
            .unwrap();
        let theirs: Vec<&str> = line.split('\'').skip(1).step_by(2).collect();
        assert_eq!(theirs, FLOW_COLORS);

        let h = html(&flow_workflow(), View::default(), false);
        let (wires, arrows) = (tags(&h, "wire"), tags(&h, "wire-arrow"));
        assert_eq!((wires.len(), arrows.len()), (10, 10));
        for i in 0..10 {
            let want = if i == 3 {
                "#123456"
            } else {
                FLOW_COLORS[i % 8]
            };
            assert_eq!(
                attr(wires[i], "style"),
                format!("stroke:{want}"),
                "wire {i}"
            );
            assert!(
                attr(arrows[i], "style").contains(&format!("stroke:{want};")),
                "arrow {i}"
            );
        }
        // The colours live in the table, not in the drawing.
        let source = include_str!("draw.rs");
        let mark =
            &source[source.find("fn wire_mark").unwrap()..source.find("const PORT_SIZE").unwrap()];
        assert!(!mark.contains('#'), "hard-coded colour in wire_mark");
    }

    #[test]
    fn w07_a_wire_from_a_switched_off_block_is_dashed_and_faint_a_chosen_one_is_thick() {
        let wf = workflow(
            &[
                block_json("a", "process", "", 0.0, 0.0, &[], &["o:json"]),
                block_json("b", "process", "", 0.0, 200.0, &[], &["o:json"]),
                block_json("t", "process", "", 500.0, 100.0, &["x:json", "y:json"], &[]),
            ],
            &[("a.o".into(), "t.x".into()), ("b.o".into(), "t.y".into())],
        );
        let status = |id: &str, state| BlockStatus {
            id: id.into(),
            state,
            queued: 0,
            inflight: 0,
        };
        let h = render(
            Stated,
            StatedProps {
                workflow: wf.clone(),
                states: vec![
                    status("a", BlockState::PausedManual),
                    status("b", BlockState::Running),
                ],
                movable: true,
            },
        );
        let (wires, arrows) = (tags(&h, "wire"), tags(&h, "wire-arrow"));
        assert_eq!(attr(wires[0], "stroke-dasharray"), "5 5");
        assert_eq!(attr(wires[0], "opacity"), "0.35");
        assert_eq!(attr(arrows[0], "opacity"), "0.35");
        assert!(!wires[1].contains("stroke-dasharray"), "on: a solid line");
        assert_eq!(attr(wires[1], "opacity"), "1");
        assert_eq!(attr(arrows[1], "opacity"), "1");
        let widths = |h: &str| -> Vec<String> {
            tags(h, "wire")
                .iter()
                .map(|w| attr(w, "stroke-width").to_owned())
                .collect()
        };
        assert_eq!(widths(&h), ["2", "2"]);
        assert_eq!(widths(&wired(&wf, None, Some(("b.o", "t.y")))), ["2", "4"]);
    }

    #[test]
    fn w08_each_wire_has_one_turning_arrow_with_its_number_and_no_delete_button() {
        let wf = workflow(
            &[
                block_json("a", "process", "", 0.0, 0.0, &[], &["o:json"]),
                block_json("b", "process", "", 500.0, 0.0, &["in:json"], &[]),
                block_json("c", "process", "", 500.0, 300.0, &["in:json"], &[]),
            ],
            &[("a.o".into(), "b.in".into()), ("a.o".into(), "c.in".into())],
        );
        let h = html(&wf, View::default(), false);
        let arrows = tags(&h, "wire-arrow");
        assert_eq!(arrows.len(), 2);
        let numbers: Vec<&str> = h
            .match_indices("data-role=\"wire-number\"")
            .map(|(at, _)| {
                let open = at + h[at..].find('>').unwrap() + 1;
                &h[open..open + h[open..].find('<').unwrap()]
            })
            .collect();
        assert_eq!(numbers, ["1", "2"], "in workflow order, from 1");

        let blocks = block_rects(&wf);
        let mut taken = vec![];
        let mut angles = vec![];
        for (i, w) in wf.wires.iter().enumerate() {
            let (from, to) = wire_ends(&wf, w).unwrap();
            let route = route_wire(from, to, &blocks, &taken);
            taken.extend(route.lanes());
            assert_eq!(
                attr(arrows[i], "transform"),
                format!(
                    "translate({:.1} {:.1}) rotate({:.1}) scale(1.000)",
                    route.mid.x, route.mid.y, route.angle
                )
            );
            angles.push(route.angle);
        }
        assert_eq!(angles, [0.0, 90.0], "level, then down the middle piece");
        assert!(!h.contains('×') && tags(&h, "wire-delete").is_empty());
    }

    #[test]
    fn w09_an_input_is_a_14_square_and_an_output_a_round_dot_on_the_block_edge() {
        let wf = workflow(
            &[block_json(
                "a",
                "process",
                "",
                0.0,
                0.0,
                &["i:text", "j:json"],
                &["o:image"],
            )],
            &[],
        );
        let h = html(&wf, View::default(), false);
        let ports = tags(&h, "port");
        assert_eq!(ports.len(), 3);
        let num = |t: &str, name: &str| attr(t, name).parse::<f64>().unwrap();
        for (i, (name, ty)) in [("a.i", "text"), ("a.j", "json")].into_iter().enumerate() {
            let t = ports.iter().find(|t| attr(t, "data-port") == name).unwrap();
            let at = port_position(Point::new(0.0, 0.0), Side::Input, i);
            assert!(t.starts_with("<rect"), "{t}");
            assert_eq!(
                (num(t, "width"), num(t, "height"), num(t, "rx")),
                (14.0, 14.0, 3.0)
            );
            assert_eq!((num(t, "x"), num(t, "y")), (at.x - 7.0, at.y - 7.0));
            assert_eq!(attr(t, "data-side"), "in");
            assert_eq!(attr(t, "data-port-type"), ty);
            assert_eq!(attr(t, "data-valid"), "true");
            assert_eq!(attr(t, "stroke-width"), "2");
            assert!(attr(t, "style").contains(&format!("stroke:{}", port_color(ty))));
        }
        let t = ports
            .iter()
            .find(|t| attr(t, "data-port") == "a.o")
            .unwrap();
        let at = port_position(Point::new(0.0, 0.0), Side::Output, 0);
        assert!(t.starts_with("<circle"), "{t}");
        assert_eq!((num(t, "cx"), num(t, "cy"), num(t, "r")), (at.x, at.y, 7.0));
        assert_eq!(attr(t, "data-side"), "out");
        assert_eq!(attr(t, "data-port-type"), "image");
        assert_eq!(attr(t, "stroke-width"), "2");
        assert!(attr(t, "style").contains(&format!("stroke:{}", port_color("image"))));
        // Nothing narrower to press than the old dot of radius 5.
        assert!(7.0 >= 5.0 && num(ports[0], "width") / 2.0 >= 5.0);
    }

    #[test]
    fn w10_the_press_area_follows_the_route_and_200_wires_draw_in_time() {
        let wf = two_blocks();
        let h = html(&wf, View::default(), false);
        let hit = tags(&h, "wire-hit");
        assert_eq!(hit.len(), 1);
        assert_eq!(attr(hit[0], "stroke-width"), "12");
        let pts: Vec<(f64, f64)> = attr(hit[0], "points")
            .split(' ')
            .map(|p| {
                let (x, y) = p.split_once(',').unwrap();
                (x.parse().unwrap(), y.parse().unwrap())
            })
            .collect();
        let (from, to) = wire_ends(&wf, &wf.wires[0]).unwrap();
        assert_eq!(
            (pts[0], *pts.last().unwrap()),
            ((from.x, from.y), (to.x, to.y))
        );
        assert!(pts.windows(2).all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1));

        let blocks: Vec<_> = (0..100)
            .map(|i| {
                block_json(
                    &format!("b{i}"),
                    "process",
                    "",
                    f64::from(i % 10) * 200.0,
                    f64::from(i / 10) * 100.0,
                    &["in:json"],
                    &["out:json"],
                )
            })
            .collect();
        let wires: Vec<_> = (0..200)
            .map(|i| {
                (
                    format!("b{}.out", i % 100),
                    format!("b{}.in", (i * 7 + 1) % 100),
                )
            })
            .collect();
        let wf = workflow(&blocks, &wires);
        let start = std::time::Instant::now();
        let h = html(&wf, View::default(), false);
        let took = start.elapsed();
        assert_eq!(h.matches("<path").count(), 200);
        assert_eq!(tags(&h, "wire-arrow").len(), 200);
        assert!(took.as_secs_f64() < 5.0, "{took:?}");
    }

    // G2c step 5 (P-01 to P-03, P-05, P-08): the frame "Bảng lắp ráp Workflow".

    /// The canvas of `wf` as the app opens it, with the view saved in `zoom` when given.
    fn frame(wf: &Workflow, zoom: Option<f64>) -> String {
        let (dir, _) = on_disk(wf);
        if let Some(zoom) = zoom {
            let saved = SavedView {
                pan_x: 0.0,
                pan_y: 0.0,
                zoom,
                ..SavedView::default()
            };
            settings::save_view(dir.path(), &saved).unwrap();
        }
        render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        )
    }

    /// The first row of the frame: everything before the drawing area.
    fn head(h: &str) -> &str {
        let from = h.find("data-role=\"frame-head\"").expect("frame head");
        let to = h.find("data-role=\"canvas\"").expect("canvas");
        assert!(from < to, "the head comes before the canvas");
        &h[from..to]
    }

    /// What a screen reader says for the button `role`: its label, else its text.
    fn name(h: &str, role: &str) -> String {
        let tag = tags(h, role)[0];
        if tag.contains(" aria-label=\"") {
            return attr(tag, "aria-label").to_owned();
        }
        let at = h.find(tag).unwrap() + tag.len() + 1;
        h[at..at + h[at..].find('<').unwrap()].to_owned()
    }

    #[test]
    fn p01_no_fixed_palette_column_and_the_frame_is_titled() {
        let h = frame(&two_blocks(), None);
        assert!(tags(&h, "palette").is_empty(), "{h}");
        assert_eq!(tags(&h, "canvas-frame").len(), 1);
        let head = head(&h);
        assert!(head.contains("Bảng lắp ráp Workflow"), "{head}");
        assert!(head.contains("<h2"), "the title is a heading");
        // The frame holds the drawing; the Inspector sits beside it, not inside.
        let inspector = h.find("data-role=\"inspector\"").expect("inspector");
        assert!(h.find("data-role=\"canvas\"").unwrap() < inspector);
    }

    #[test]
    fn p02_the_count_chip_shows_the_real_number_of_blocks_and_wires() {
        let wf = two_blocks();
        assert_eq!(count_label(&wf), "2 module · 1 dây nối");
        let h = frame(&wf, None);
        let chip = tags(&h, "count");
        assert_eq!(chip.len(), 1);
        let at = h.find(chip[0]).unwrap() + chip[0].len() + 1;
        assert!(
            h[at..].starts_with("2 module · 1 dây nối"),
            "{}",
            &h[at..at + 40]
        );

        // One more block, then one wire less.
        let mut blocks = vec![
            block_json("a", "manual_input", "", 30.0, 50.0, &[], &["text:json"]),
            block_json("b", "process", "", 300.0, 80.0, &["in:json"], &["out:json"]),
        ];
        blocks.push(block_json(
            "c",
            "process",
            "",
            600.0,
            80.0,
            &["in:json"],
            &[],
        ));
        let wired = [("a.text".to_owned(), "b.in".to_owned())];
        assert_eq!(
            count_label(&workflow(&blocks, &wired)),
            "3 module · 1 dây nối"
        );
        assert_eq!(count_label(&workflow(&blocks, &[])), "3 module · 0 dây nối");
        assert_eq!(count_label(&workflow(&[], &[])), "0 module · 0 dây nối");
        assert!(frame(&workflow(&blocks, &[]), None).contains("3 module · 0 dây nối"));
    }

    #[test]
    fn p03_the_toolbar_is_in_the_head_with_every_button_in_order_and_named() {
        let h = frame(&two_blocks(), Some(1.5));
        let head = head(&h);
        let bars = tags(head, "frame-toolbar");
        assert_eq!(bars.len(), 1);
        assert_eq!(attr(bars[0], "role"), "toolbar");
        assert!(!attr(bars[0], "aria-label").is_empty());

        let order = [
            ("zoom-out", "Thu nhỏ sơ đồ"),
            ("zoom-pct", "150%"),
            ("zoom-in", "Phóng to sơ đồ"),
            ("fit", "Vừa khung"),
            ("toggle-inspector", "Ẩn hoạt động"),
            ("add-block", "+ Thêm module"),
            ("tidy", "Xếp gọn"),
            ("undo", "Hoàn tác"),
            ("redo", "Làm lại"),
        ];
        let mut last = head.find("data-role=\"frame-toolbar\"").unwrap();
        for (role, label) in order {
            let at = head
                .find(&format!("data-role=\"{role}\""))
                .unwrap_or_else(|| panic!("no {role} in the head"));
            assert!(at > last, "{role} is out of order");
            last = at;
            assert_eq!(name(head, role), label, "{role}");
        }
        // `-` and `+` show their sign.
        for (role, sign) in [("zoom-out", ">-<"), ("zoom-in", ">+<")] {
            let tag = tags(head, role)[0];
            let at = head.find(tag).unwrap();
            assert!(head[at..].starts_with(&format!("{tag}{sign}")), "{role}");
        }
        assert_eq!(tags(&h, "palette").len(), 0);
    }

    #[test]
    fn p05_the_add_drawer_starts_closed_and_nothing_about_it_is_saved() {
        let (dir, _) = on_disk(&two_blocks());
        let files = |dir: &Path| {
            let mut all = Vec::new();
            let mut todo = vec![dir.to_path_buf()];
            while let Some(d) = todo.pop() {
                for e in std::fs::read_dir(d).unwrap().flatten() {
                    match e.path() {
                        p if p.is_dir() => todo.push(p),
                        p => all.push((p.clone(), std::fs::read(&p).unwrap())),
                    }
                }
            }
            all.sort();
            all
        };
        let before = files(dir.path());
        let h = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: true,
            },
        );
        assert!(tags(&h, "add-drawer").is_empty(), "closed at the start");
        assert!(tags(&h, "palette").is_empty());
        let add = tags(&h, "add-block")[0];
        assert_eq!(attr(add, "aria-expanded"), "false");
        assert!(!add.contains(" disabled="), "an editable canvas can add");
        assert_eq!(files(dir.path()), before, "opening a canvas writes nothing");

        // A canvas held by another process cannot add, so its button is off.
        let held = render(
            Open,
            OpenProps {
                dir: dir.path().to_path_buf(),
                grid: false,
                editable: false,
            },
        );
        assert!(tags(&held, "add-block")[0].contains(" disabled="));
    }

    #[test]
    fn p08_the_head_uses_theme_colours_only_and_a_big_workflow_still_draws_in_time() {
        let h = frame(&two_blocks(), None);
        let head = head(&h);
        for fixed in ["#", "rgb", "hsl"] {
            assert!(!head.contains(fixed), "fixed colour {fixed} in {head}");
        }
        assert!(
            head.contains("var(--accent-c)"),
            "the add button takes the accent"
        );
        assert!(head.contains("var(--surface-2)"));
        assert!(head.contains("var(--border-c)"));

        // Three inputs and outputs per block, so 294 wires reach 100 blocks without a loop.
        let blocks: Vec<_> = (0..100)
            .map(|i| {
                block_json(
                    &format!("b{i}"),
                    "process",
                    "",
                    f64::from(i % 10) * 200.0,
                    f64::from(i / 10) * 100.0,
                    &["a:json", "b:json", "c:json"],
                    &["o:json", "p:json", "q:json"],
                )
            })
            .collect();
        let wires: Vec<_> = (1..=3)
            .flat_map(|d| {
                (0..100 - d).map(move |i| {
                    let port = ["a", "b", "c"][d - 1];
                    let out = ["o", "p", "q"][d - 1];
                    (format!("b{i}.{out}"), format!("b{}.{port}", i + d))
                })
            })
            .collect();
        assert_eq!(wires.len(), 294);
        let big = workflow(&blocks, &wires);
        let start = std::time::Instant::now();
        let h = frame(&big, None);
        let took = start.elapsed();
        assert!(h.contains("100 module · 294 dây nối"), "{}", &h[..300]);
        assert_eq!(tags(&h, "block").len(), 100);
        assert!(took.as_secs_f64() < 5.0, "{took:?}");
    }

    // G2c-7: the fit takes in the wires that go round the blocks, and a workflow with no block
    // positions is laid out when it is opened.

    /// A column of three blocks: each wire leaves a block on its right and enters the next on its
    /// left, so it has to go round the outside of the column.
    fn column() -> Workflow {
        workflow(
            &[
                block_json("a", "process", "", 40.0, 40.0, &[], &["o:json"]),
                block_json("b", "process", "", 40.0, 240.0, &["i:json"], &["o:json"]),
                block_json("c", "process", "", 40.0, 440.0, &["i:json"], &[]),
            ],
            &[("a.o".into(), "b.i".into()), ("b.o".into(), "c.i".into())],
        )
    }

    #[test]
    fn g2c7_fit_keeps_every_wire_and_its_number_inside_the_frame() {
        let wf = column();
        let viewport = (400.0, 3000.0);
        // No margin: anything the fit leaves out of the rectangles falls outside the frame.
        let view = View::fit(&fit_rects(&wf), viewport, 0.0);
        let routes = wire_routes(&wf, &block_rects(&wf));
        assert_eq!(routes.len(), 2);
        for (_, _, route) in routes {
            // The number sits on `mid`; its triangle reaches `WIRE_PAD` canvas px round it.
            let mut spots: Vec<Point> = route.points.clone();
            spots.extend([-WIRE_PAD, WIRE_PAD].into_iter().flat_map(|d| {
                [
                    Point::new(route.mid.x + d, route.mid.y + d),
                    Point::new(route.mid.x + d, route.mid.y - d),
                ]
            }));
            for p in spots {
                let s = view.to_screen(p);
                assert!(
                    (0.0..=viewport.0).contains(&s.x) && (0.0..=viewport.1).contains(&s.y),
                    "{p:?} falls at {s:?}, outside {viewport:?}"
                );
            }
        }
    }

    #[test]
    fn g2c7_fit_of_a_workflow_without_wires_is_the_blocks_alone() {
        let wf = two_blocks();
        let wf = Workflow {
            wires: Vec::new(),
            ..wf
        };
        assert_eq!(fit_rects(&wf), block_rects(&wf));
        assert!(
            fit_rects(&Workflow::from_json(r#"{"schema_version":1,"blocks":[]}"#).unwrap())
                .is_empty()
        );
    }

    /// Three blocks in a file that has no `position` on any of them.
    fn unplaced_json() -> String {
        r#"{"schema_version":1,"blocks":[
            {"id":"a","kind":"process","outputs":[{"name":"o","type":"json"}]},
            {"id":"b","kind":"process","inputs":[{"name":"i","type":"json"}],"outputs":[{"name":"o","type":"json"}]},
            {"id":"c","kind":"process","inputs":[{"name":"i","type":"json"}]}],
           "wires":[{"from":"a.o","to":"b.i"},{"from":"b.o","to":"c.i"}]}"#
            .to_owned()
    }

    #[component]
    fn OpenWithEngine(dir: PathBuf, editable: bool) -> Element {
        use_context_provider(Context::new);
        rsx! { WorkflowCanvas { dir, grid: false, editable } }
    }

    fn open_with_engine(dir: &Path, editable: bool) -> String {
        render(
            OpenWithEngine,
            OpenWithEngineProps {
                dir: dir.to_path_buf(),
                editable,
            },
        )
    }

    #[test]
    fn g2c7_blocks_with_no_positions_are_laid_out_apart_when_the_canvas_opens() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("workflow.json");
        std::fs::write(&file, unplaced_json()).unwrap();
        let h = open_with_engine(dir.path(), true);
        assert_eq!(tags(&h, "block").len(), 3);

        let wf = Workflow::load(dir.path()).unwrap();
        let rects = block_rects(&wf);
        // `tidy` moves nothing that has its own place on the grid and overlaps no other block.
        let tidy_at = tidy(&rects);
        for (b, p) in wf.blocks.iter().zip(&tidy_at) {
            assert_eq!(
                (b.position.x, b.position.y),
                (p.x, p.y),
                "{} overlaps",
                b.id
            );
        }
        let distinct: BTreeSet<_> = wf
            .blocks
            .iter()
            .map(|b| (b.position.x as i64, b.position.y as i64))
            .collect();
        assert_eq!(distinct.len(), 3, "no two blocks share a corner");
        assert!(
            wf.blocks
                .iter()
                .all(|b| b.position.x > 0.0 && b.position.y > 0.0)
        );
    }

    #[test]
    fn g2c7_a_placed_workflow_a_single_block_and_a_locked_canvas_are_left_alone() {
        let untouched = |json: &str, editable: bool| {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("workflow.json");
            std::fs::write(&file, json).unwrap();
            open_with_engine(dir.path(), editable);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), json);
        };
        untouched(&serde_json_string(&two_blocks()), true);
        untouched(
            r#"{"schema_version":1,"blocks":[{"id":"a","kind":"process"}]}"#,
            true,
        );
        untouched(&unplaced_json(), false);
    }

    #[component]
    fn AiDrawing(workflow: Workflow, models: String) -> Element {
        use_context_provider(|| {
            let ctx = Context::new();
            // Leaked on purpose: the list stays provided for this one render.
            std::mem::forget(ahw_core::ai::models::provide(&ctx, Path::new(&models)));
            ctx
        });
        rsx! { svg { {drawing(&workflow, View::default(), false, true)} } }
    }

    /// A-25: an `ai` block is drawn in the group blue and its note is the name of its model,
    /// "Chưa chọn model" when it has none, the stored id when the model is gone.
    #[test]
    fn a25_01_an_ai_block_is_blue_and_notes_its_model() {
        use ahw_core::ai::models::{ModelDef, ModelKind, Models};
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("models.json");
        let def = ModelDef {
            id: "m1".into(),
            name: "Claude Sonnet".into(),
            kind: ModelKind::OpenAi,
            model_id: "x".into(),
            endpoint: "http://127.0.0.1:1/v1".into(),
            key_env: String::new(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 1000,
            max_parallel: 1,
        };
        ahw_core::command::add_model(&Models::open(&path), def).unwrap();
        let ai = |id: &str, config: &str| {
            format!(
                r#"{{"id":"{id}","kind":"ai","position":{{"x":0,"y":0}},"config":{config},"inputs":[{{"name":"in","type":"json"}}],"outputs":[{{"name":"out","type":"json"}}]}}"#
            )
        };
        let wf = workflow(
            &[
                ai("a", r#"{"model":"m1"}"#),
                ai("b", r#"{"model":null}"#),
                ai("c", r#"{"model":"gone"}"#),
            ],
            &[],
        );
        let h = render(
            AiDrawing,
            AiDrawingProps {
                workflow: wf,
                models: path.to_string_lossy().into_owned(),
            },
        );
        for id in ["a", "b", "c"] {
            assert!(card(&h, id).contains("--group:#7aaaff"), "{id}");
            assert_eq!(text_of(card(&h, id), "block-group"), "PHÒNG AI");
        }
        assert_eq!(text_of(card(&h, "a"), "block-note"), "Claude Sonnet");
        assert_eq!(
            text_of(card(&h, "b"), "block-note"),
            crate::strings::t("config.no_model")
        );
        assert_eq!(text_of(card(&h, "c"), "block-note"), "gone");
    }
}

/// G7 L5, LN-34: the chip of a block card whose jobs wait for the plugin.
#[cfg(test)]
mod g7_tests {
    use super::*;

    #[test]
    fn ln_34_the_card_chip_says_waiting_with_the_reason() {
        #[allow(non_snake_case)]
        fn Mark() -> Element {
            rsx! { svg { {waiting_mark(&waiting_text("chờ check trả lời", "m"), 2)} } }
        }
        let mut dom = VirtualDom::new(Mark);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("data-chip=\"waiting\""), "{h}");
        assert!(h.contains("Đang chờ: chờ check trả lời (+2)"), "{h}");
    }
}

#[cfg(test)]
mod g11_tests {
    use super::*;

    fn rw_card(config: &str) -> String {
        let wf = Workflow::from_json(&format!(
            r#"{{"schema_version":1,"blocks":[{{"id":"rw1","kind":"run_workflow","position":{{"x":0,"y":0}},"config":{config},"inputs":[{{"name":"data","type":"json"}},{{"name":"files","type":"file"}}],"outputs":[{{"name":"out","type":"json"}}]}}]}}"#
        ))
        .unwrap();
        let mut dom = VirtualDom::new_with_props(
            CanvasRoot,
            CanvasRootProps {
                workflow: wf,
                view: View::default(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[component]
    fn CanvasRoot(workflow: Workflow, view: View) -> Element {
        rsx! { svg { {drawing(&workflow, view, false, true)} } }
    }

    #[test]
    fn rw28_run_workflow_node_displays_target_workflow_and_block() {
        let h = rw_card(r#"{"workflow":"wf-orders","block":"parse_step"}"#);
        let at = h.find("data-role=\"block-note\"").expect("block-note");
        let after = &h[at..];
        let body = &after[after.find('>').unwrap() + 1..after.find("</text>").unwrap()];
        assert!(
            body.contains("wf-orders") && body.contains("parse_step"),
            "node subtitle must show target workflow & block: {body}"
        );

        let self_h = rw_card(r#"{"workflow":"__self__","block":"src1"}"#);
        let s_at = self_h.find("data-role=\"block-note\"").unwrap();
        let s_after = &self_h[s_at..];
        let s_body = &s_after[s_after.find('>').unwrap() + 1..s_after.find("</text>").unwrap()];
        assert!(
            s_body.contains("src1"),
            "self target node subtitle must show target block: {s_body}"
        );
    }
}
