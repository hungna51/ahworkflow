//! The rich table of a plugin tab (G14 A2): coloured labels, person cards, a colour for a whole
//! row, group rows that fold, and a first column that stays while the table scrolls sideways.
//! It draws a `TabBody::Table` whose `More` carries the rich parts; any other table is drawn by
//! `plugin_tab.rs` as before (G14 item 5).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ahw_core::plugin_tab::{Cell, GroupRow, More, Pill, Rgb};
use dioxus::prelude::*;

use crate::listbox::Point;
use crate::plugin_chon::{Pick, Tri, click, click_all, tri};
use crate::plugin_form::{contrast, pill};
use crate::plugin_tab::{Run, Target};
use crate::strings::t;

/// `--surface` and `--text` of the two themes (see `docs/prototype`; a test keeps them equal).
const DARK: (Rgb, Rgb) = (
    Rgb {
        r: 0x1b,
        g: 0x1b,
        b: 0x1c,
    },
    Rgb {
        r: 0xf3,
        g: 0xf4,
        b: 0xf6,
    },
);
const LIGHT: (Rgb, Rgb) = (
    Rgb {
        r: 0xff,
        g: 0xff,
        b: 0xff,
    },
    Rgb {
        r: 0x10,
        g: 0x2a,
        b: 0x43,
    },
);
/// How much of a row's colour is mixed into the surface, and the lighter mix used when the
/// first does not leave the plain text readable (G14 item 9).
const TINT: u8 = 35;
const TINT_LOW: u8 = 20;
const READABLE: f64 = 4.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Dark,
    Light,
}

/// `color-mix(in srgb, color pct%, surface)` worked out by hand.
fn mix(color: Rgb, surface: Rgb, pct: u8) -> Rgb {
    let p = f64::from(pct) / 100.0;
    let m = |c: u8, s: u8| (f64::from(c) * p + f64::from(s) * (1.0 - p)).round() as u8;
    Rgb {
        r: m(color.r, surface.r),
        g: m(color.g, surface.g),
        b: m(color.b, surface.b),
    }
}

/// Does the plain text of the theme read on `color` mixed in at `pct`%?
pub fn row_tint_ok(color: Rgb, look: Look, pct: u8) -> bool {
    let (surface, text) = if look == Look::Dark { DARK } else { LIGHT };
    contrast(text, mix(color, surface, pct)) >= READABLE
}

/// The share of `color` to mix in for `look`: [`TINT`], or [`TINT_LOW`] when that is too much.
pub fn row_tint_pct(color: Rgb, look: Look) -> u8 {
    if row_tint_ok(color, look, TINT) {
        TINT
    } else {
        TINT_LOW
    }
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The background of a row of colour `color`: exact chosen colour with readable foreground text.
fn row_background(color: Option<Rgb>) -> String {
    match color {
        None => "background-color:var(--surface)".into(),
        Some(c) => {
            let dark_fg = Rgb {
                r: 0x11,
                g: 0x18,
                b: 0x27,
            };
            let light_fg = Rgb {
                r: 0xf3,
                g: 0xf4,
                b: 0xf6,
            };
            let fg = if contrast(dark_fg, c) >= contrast(light_fg, c) {
                "#111827"
            } else {
                "#f3f4f6"
            };
            format!("background-color:{};color:{fg}", hex(c))
        }
    }
}

/// Which rows show, given the group rows that are folded (by row index). A folded group hides
/// its rows up to the next group of the same or a higher level, and so the groups inside it.
pub fn visible_rows(group: &[Option<GroupRow>], folded: &BTreeSet<usize>) -> Vec<bool> {
    let mut hiding: Option<u8> = None;
    group
        .iter()
        .enumerate()
        .map(|(i, g)| match g {
            Some(g) => {
                if let Some(level) = hiding {
                    if g.level > level {
                        return false;
                    }
                    hiding = None;
                }
                if folded.contains(&i) {
                    hiding = Some(g.level);
                }
                true
            }
            None => hiding.is_none(),
        })
        .collect()
}

/// What a press on a data row runs.
pub fn row_run(section: Option<usize>, id: &str) -> Run {
    Run {
        section,
        target: Target::Row(id.to_owned()),
        values: vec![],
    }
}

const CELL: &str = "max-w-[24rem] truncate whitespace-nowrap border-b border-[var(--border-c)] px-3 py-1.5 align-middle";
const HEAD: &str = "max-w-[16rem] truncate whitespace-nowrap border-b border-[var(--border-c)] px-3 py-2 text-xs font-semibold uppercase text-[var(--text-muted)]";
const STICKY: &str = "sticky left-0 z-10";

fn person(p: &Pill) -> Element {
    let dot = p.color.map(|c| format!("background-color:{}", hex(c)));
    rsx! {
        span {
            class: "inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-lg border border-[var(--border-c)] bg-[var(--hover-bg)] px-2 py-0.5 text-xs text-[var(--text)]",
            title: p.label.clone(),
            "data-role": "table-person",
            span {
                class: if p.color.is_none() { "h-2.5 w-2.5 shrink-0 rounded-full bg-[var(--text-muted)]" } else { "h-2.5 w-2.5 shrink-0 rounded-full" },
                style: dot,
                "data-neutral": p.color.is_none().then_some("true"),
                "aria-hidden": "true",
            }
            span { class: "truncate", {p.label.clone()} }
        }
    }
}

fn more_chip(hidden: usize) -> Element {
    rsx! {
        if hidden > 0 {
            span {
                class: "shrink-0 text-xs text-[var(--text-muted)]",
                title: format!("{hidden} {}", t("plugintab.hidden")),
                "data-role": "table-more",
                {format!("+{hidden}")}
            }
        }
    }
}

fn cell_body(cell: Option<&Cell>, text: &str) -> Element {
    match cell {
        Some(Cell::Pills { items, hidden }) => rsx! {
            span { class: "flex items-center gap-1 overflow-hidden",
                for p in items.iter() { {pill(&p.label, p.color)} }
                {more_chip(*hidden)}
            }
        },
        Some(Cell::People { items, hidden }) => rsx! {
            span { class: "flex items-center gap-1 overflow-hidden",
                for p in items.iter() { {person(p)} }
                {more_chip(*hidden)}
            }
        },
        _ => rsx! { {text.to_owned()} },
    }
}

pub const ZOOM_MIN: u16 = 60;
pub const ZOOM_MAX: u16 = 150;
pub const ZOOM_STEP: u16 = 10;
pub const ZOOM_DEFAULT: u16 = 100;

/// Rounds and clamps a table zoom percentage to `[ZOOM_MIN, ZOOM_MAX]`.
pub fn clamp_zoom(v: u16) -> u16 {
    let rounded = ((v + ZOOM_STEP / 2) / ZOOM_STEP) * ZOOM_STEP;
    rounded.clamp(ZOOM_MIN, ZOOM_MAX)
}

fn zoom_path() -> std::path::PathBuf {
    crate::data_dir().join("orders-zoom.json")
}

/// Loads saved zoom percentages per order source from `orders-zoom.json`.
pub fn load_zooms() -> BTreeMap<String, u16> {
    let Ok(s) = std::fs::read_to_string(zoom_path()) else {
        return BTreeMap::new();
    };
    serde_json::from_str::<BTreeMap<String, u16>>(&s)
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k, clamp_zoom(v)))
        .collect()
}

/// Saves zoom percentages per order source to `orders-zoom.json` (best effort).
pub fn save_zooms(map: &BTreeMap<String, u16>) {
    let path = zoom_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(map) {
        let _ = std::fs::write(path, json);
    }
}

#[component]
pub fn RichTable(
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    more: More,
    rows_run: Option<EventHandler<Run>>,
    #[props(default)] section: Option<usize>,
    #[props(default)] disabled: bool,
    /// The group rows folded at the start; a screen drawn again starts with none (item 11).
    #[props(default)]
    folded: BTreeSet<usize>,
    /// A key for each row (G14 item 6.5: a data row by its group and `ID`); empty keys the rows by place.
    #[props(default)]
    row_keys: Vec<String>,
    /// Choosing orders (G14 v2 item 14); a table without it has no circles.
    #[props(default)]
    pick: Option<Pick>,
    /// A right click on a row, or the Menu key on its circle: the row and where the menu opens.
    #[props(default)]
    on_menu: Option<EventHandler<(String, Option<Point>)>>,
    /// The pages come as the table scrolls: called near the bottom while there are more.
    #[props(default)]
    on_end: Option<EventHandler<()>>,
    /// "Đang tải…" under the last row.
    #[props(default)]
    loading: bool,
    /// Shrink to fit the remaining height of a bounded flex column (the Orders tab).
    #[props(default)]
    fill: bool,
    /// Table zoom percentage (60..=150, default 100).
    #[props(default = 100)]
    zoom: u16,
    /// Called when the user zooms with Ctrl+wheel or Ctrl+`-`/`+`/`0`.
    #[props(default)]
    on_zoom: Option<EventHandler<u16>>,
) -> Element {
    let folded = use_signal(|| folded);
    let shown = visible_rows(&more.group, &folded.read());
    let span = columns.len().max(1);
    // The orders on screen, in order: what a Shift-click and the circle of the header work on.
    let on_screen: Rc<[String]> = (0..rows.len())
        .filter(|&r| {
            shown.get(r).copied().unwrap_or(true) && more.group.get(r).is_none_or(Option::is_none)
        })
        .filter_map(|r| more.row_ids.get(r).filter(|i| !i.is_empty()).cloned())
        .collect();
    let chosen = pick.map(|p| p.ids.read().clone()).unwrap_or_default();
    let any = !chosen.is_empty();
    let head = tri(&on_screen, &chosen);
    rsx! {
        div {
            class: if fill {
                "max-w-full min-h-0 min-w-0 overflow-x-auto overflow-y-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]"
            } else {
                "max-w-full min-w-0 shrink-0 overflow-x-auto overflow-y-auto max-h-[calc(100vh-14rem)] rounded-lg border border-[var(--border-c)] bg-[var(--surface)]"
            },
            "data-role": "plugin-tab-scroll",
            "data-rich": "true",
            tabindex: "0",
            onscroll: move |e| {
                if let Some(on_end) = on_end
                    && crate::status::at_bottom(e.scroll_top(), e.scroll_height(), e.client_height())
                {
                    on_end.call(());
                }
            },
            onwheel: move |e: WheelEvent| {
                if e.modifiers().ctrl()
                    && let Some(on_zoom) = on_zoom
                {
                    let dy = e.delta().strip_units().y;
                    if dy < 0.0 {
                        e.prevent_default();
                        on_zoom.call(clamp_zoom(zoom.saturating_add(ZOOM_STEP)));
                    } else if dy > 0.0 {
                        e.prevent_default();
                        on_zoom.call(clamp_zoom(zoom.saturating_sub(ZOOM_STEP)));
                    }
                }
            },
            onkeydown: move |e| {
                if e.modifiers().ctrl()
                    && let Some(on_zoom) = on_zoom
                    && let Key::Character(c) = e.key()
                {
                    match c.as_str() {
                        "-" | "_" => {
                            e.prevent_default();
                            e.stop_propagation();
                            on_zoom.call(clamp_zoom(zoom.saturating_sub(ZOOM_STEP)));
                            return;
                        }
                        "+" | "=" => {
                            e.prevent_default();
                            e.stop_propagation();
                            on_zoom.call(clamp_zoom(zoom.saturating_add(ZOOM_STEP)));
                            return;
                        }
                        "0" => {
                            e.prevent_default();
                            e.stop_propagation();
                            on_zoom.call(ZOOM_DEFAULT);
                            return;
                        }
                        _ => {}
                    }
                }
                if let Some(mut p) = pick
                    && e.key() == Key::Escape
                    && !p.ids.peek().is_empty()
                {
                    e.stop_propagation();
                    p.ids.set(Default::default());
                    p.anchor.set(None);
                }
            },
            table {
                class: "w-full border-collapse text-left text-sm",
                style: (zoom != ZOOM_DEFAULT).then(|| format!("zoom:{zoom}%")),
                "data-role": "plugin-tab-table",
                thead {
                    tr {
                        for (c, name) in columns.iter().enumerate() {
                            th {
                                class: if c == 0 { format!("{HEAD} {STICKY}") } else { HEAD.to_owned() },
                                style: (c == 0).then_some("background-color:var(--surface)"),
                                scope: "col",
                                title: name.clone(),
                                if c == 0 && let Some(p) = pick {
                                    span { class: "flex items-center gap-2",
                                        {circle(head, true, "orders-select-all", t("orders.select_all"), {
                                            let on_screen = on_screen.clone();
                                            move |_| {
                                                let mut p = p;
                                                click_all(&on_screen, &mut p);
                                            }
                                        })}
                                        {name.clone()}
                                    }
                                } else {
                                    {name.clone()}
                                }
                            }
                        }
                    }
                }
                tbody {
                    for (r, row) in rows.iter().enumerate() {
                        if shown.get(r).copied().unwrap_or(true) {
                            Fragment { key: "{row_keys.get(r).cloned().unwrap_or_else(|| r.to_string())}",
                                if let Some(Some(g)) = more.group.get(r) {
                                    {group_row(r, g, span, folded)}
                                } else {
                                    {data_row(r, row, &more, section, disabled, rows_run, pick.map(|p| Choose { pick: p, any, on_screen: on_screen.clone(), on_menu }))}
                                }
                            }
                        }
                    }
                }
            }
            if loading {
                p { class: "px-3 py-2 text-xs text-[var(--text-muted)]", role: "status", "data-role": "orders-loading-more",
                    {t("plugintab.loading")}
                }
            }
        }
    }
}

/// What a data row needs to be chosen.
#[derive(Clone)]
struct Choose {
    pick: Pick,
    /// Some order is chosen: every row shows its circle.
    any: bool,
    on_screen: Rc<[String]>,
    on_menu: Option<EventHandler<(String, Option<Point>)>>,
}

/// The round check box: empty, ticked, or a dash when only some are.
fn circle(
    state: Tri,
    show: bool,
    role: &'static str,
    label: &str,
    on: impl FnMut(MouseEvent) + 'static,
) -> Element {
    let mut on = on;
    rsx! {
        button {
            r#type: "button",
            role: "checkbox",
            "aria-checked": match state { Tri::All => "true", Tri::Some => "mixed", Tri::None => "false" },
            "aria-label": label.to_owned(),
            "data-role": role,
            class: format!(
                "flex h-4 w-4 shrink-0 items-center justify-center rounded-full border text-[10px] leading-none focus-visible:opacity-100 {} {}",
                if state == Tri::None { "border-[var(--text-muted)]" } else { "border-[var(--accent-c)] bg-[var(--accent-c)] text-[var(--accent-fg)]" },
                if show { "opacity-100" } else { "opacity-0 group-hover:opacity-100" },
            ),
            onclick: move |e| {
                e.stop_propagation();
                on(e);
            },
            {match state { Tri::All => "✓", Tri::Some => "–", Tri::None => "" }}
        }
    }
}

fn group_row(r: usize, g: &GroupRow, span: usize, mut folded: Signal<BTreeSet<usize>>) -> Element {
    let open = !folded.read().contains(&r);
    let pad = if g.level >= 2 { "pl-6 pr-3" } else { "px-3" };
    rsx! {
        tr { "data-group": g.level.to_string(),
            td {
                colspan: span.to_string(),
                class: "border-b border-[var(--border-c)] bg-[var(--surface-2)]",
                button {
                    r#type: "button",
                    class: format!("flex w-full items-center gap-2 py-2 text-left font-semibold {pad}"),
                    "aria-expanded": open.to_string(),
                    onclick: move |_| {
                        let mut f = folded.write();
                        if !f.remove(&r) {
                            f.insert(r);
                        }
                    },
                    span { "aria-hidden": "true", {if open { "▾" } else { "▸" }} }
                    span { class: "truncate", {g.label.clone()} }
                    span {
                        class: "rounded-lg bg-[var(--hover-bg)] px-2 text-xs font-normal text-[var(--text-muted)]",
                        {g.count.to_string()}
                    }
                }
            }
        }
    }
}

fn data_row(
    r: usize,
    row: &[String],
    more: &More,
    section: Option<usize>,
    disabled: bool,
    rows_run: Option<EventHandler<Run>>,
    choose: Option<Choose>,
) -> Element {
    let mut background = row_background(more.row_color.get(r).copied().flatten());
    let id = more.row_ids.get(r).filter(|id| !id.is_empty()).cloned();
    let press = rows_run.zip(id.clone());
    let cells = more.cells.get(r);
    let on = choose
        .as_ref()
        .zip(id.as_ref())
        .is_some_and(|(c, id)| c.pick.ids.read().contains(id));
    // Always set, so that a row that stops being chosen loses the tint (the webview keeps the old property otherwise).
    background.push_str(if on {
        ";background-image:linear-gradient(color-mix(in srgb, var(--accent-c) 16%, transparent), color-mix(in srgb, var(--accent-c) 16%, transparent))"
    } else if choose.is_some() {
        ";background-image:none"
    } else {
        ""
    });
    let accent = choose.is_some().then_some(if on {
        "box-shadow:inset 3px 0 0 var(--accent-c)"
    } else {
        "box-shadow:none"
    });
    rsx! {
        tr {
            class: format!("group {}", if press.is_some() { "cursor-pointer hover:brightness-95" } else { "" }),
            style: background.clone(),
            "data-row": id.clone(),
            "data-selected": on.then_some("true"),
            onkeydown: {
                let (choose, id) = (choose.clone(), id.clone());
                move |e: KeyboardEvent| {
                    let menu_key = e.key() == Key::ContextMenu
                        || (e.key() == Key::F10 && e.modifiers().shift());
                    if let (true, Some(c), Some(id)) = (menu_key, &choose, &id) {
                        e.prevent_default();
                        let (mut p, id, menu) = (c.pick, id.clone(), c.on_menu);
                        if !p.ids.peek().contains(&id) {
                            p.ids.set(std::iter::once(id.clone()).collect());
                            p.anchor.set(Some(id.clone()));
                        }
                        // The keyboard has no pointer: the menu opens under the circle.
                        spawn(async move {
                            let (x, y) = document::eval("const r = document.activeElement.getBoundingClientRect(); return [r.left, r.bottom];")
                                .join::<(f64, f64)>()
                                .await
                                .unwrap_or_default();
                            if let Some(menu) = menu {
                                menu.call((id, Some((x, y))));
                            }
                        });
                    }
                }
            },
            oncontextmenu: {
                let (choose, id) = (choose.clone(), id.clone());
                move |e: MouseEvent| {
                    if let (Some(c), Some(id)) = (&choose, &id) {
                        e.prevent_default();
                        let mut p = c.pick;
                        // A row outside the chosen ones becomes the only one chosen; inside, the choice stays.
                        if !p.ids.peek().contains(id) {
                            p.ids.set(std::iter::once(id.clone()).collect());
                            p.anchor.set(Some(id.clone()));
                        }
                        if let Some(menu) = c.on_menu {
                            let at = e.client_coordinates();
                            menu.call((id.clone(), Some((at.x, at.y))));
                        }
                    }
                }
            },
            onclick: {
                let press = press.clone();
                move |_| {
                    if let Some((run, id)) = &press {
                        run.call(row_run(section, id));
                    }
                }
            },
            for (c, text) in row.iter().enumerate() {
                td {
                    class: if c == 0 { format!("{CELL} {STICKY}") } else { CELL.to_owned() },
                    style: (c == 0).then(|| match accent { Some(a) => format!("{background};{a}"), None => background.clone() }),
                    title: text.clone(),
                    if c == 0 && let Some((ch, id)) = choose.as_ref().zip(id.as_ref()) {
                        span { class: "flex items-center gap-2",
                            {circle(if on { Tri::All } else { Tri::None }, ch.any, "orders-select", t("orders.select_row"), {
                                let (ch, id) = (ch.clone(), id.clone());
                                move |e: MouseEvent| {
                                    let mut p = ch.pick;
                                    click(&ch.on_screen, &mut p, &id, e.modifiers().shift());
                                }
                            })}
                            if press.is_some() {
                                button { class: "min-w-0 truncate rounded-lg text-left disabled:opacity-50", r#type: "button", disabled,
                                    {if text.is_empty() { id.clone() } else { text.clone() }}
                                }
                            } else {
                                span { class: "min-w-0 truncate", {if text.is_empty() { id.clone() } else { text.clone() }} }
                            }
                        }
                    } else if c == 0 && press.is_some() {
                        button { class: "rounded-lg text-left disabled:opacity-50", r#type: "button", disabled,
                            {if text.is_empty() { id.clone().unwrap_or_default() } else { text.clone() }}
                        }
                    } else {
                        {cell_body(cells.and_then(|v| v.get(c)), text)}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSS: &str = include_str!("../assets/app.css");

    fn rgb(s: &str) -> Rgb {
        let n = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap();
        Rgb {
            r: n(1),
            g: n(3),
            b: n(5),
        }
    }

    fn pl(label: &str, color: Option<&str>) -> Pill {
        Pill {
            label: label.into(),
            color: color.map(rgb),
        }
    }

    fn pills(items: Vec<Pill>, hidden: usize) -> Cell {
        Cell::Pills { items, hidden }
    }

    fn txt(s: &str) -> Cell {
        Cell::Text(s.into())
    }

    enum Spec {
        Row(&'static str, Vec<Cell>, Option<&'static str>),
        Group(&'static str, usize, u8),
    }

    fn plain(c: &Cell) -> String {
        match c {
            Cell::Text(t) => t.clone(),
            Cell::Pills { items, .. } | Cell::People { items, .. } => items
                .iter()
                .map(|p| p.label.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    fn build(specs: Vec<Spec>) -> (Vec<Vec<String>>, More) {
        let (mut rows, mut more) = (vec![], More::default());
        for s in specs {
            match s {
                Spec::Row(id, cells, color) => {
                    rows.push(cells.iter().map(plain).collect());
                    more.row_ids.push(id.into());
                    more.cells.push(cells);
                    more.row_color.push(color.map(rgb));
                    more.group.push(None);
                }
                Spec::Group(label, count, level) => {
                    rows.push(vec![
                        format!("{label} ({count})"),
                        String::new(),
                        String::new(),
                    ]);
                    more.row_ids.push(String::new());
                    more.cells.push(vec![]);
                    more.row_color.push(None);
                    more.group.push(Some(GroupRow {
                        label: label.into(),
                        count,
                        level,
                    }));
                }
            }
        }
        (rows, more)
    }

    #[derive(Props, Clone, PartialEq)]
    struct P {
        rows: Vec<Vec<String>>,
        more: More,
        folded: BTreeSet<usize>,
        press: bool,
    }

    #[allow(non_snake_case)]
    fn Root(p: P) -> Element {
        let run = use_callback(|_: Run| {});
        rsx! {
            RichTable {
                columns: vec!["Mã".to_owned(), "Trạng thái".to_owned(), "Người".to_owned()],
                rows: p.rows,
                more: p.more,
                rows_run: p.press.then_some(run),
                folded: p.folded,
            }
        }
    }

    fn render(specs: Vec<Spec>, folded: &[usize], press: bool) -> String {
        let (rows, more) = build(specs);
        let mut dom = VirtualDom::new_with_props(
            Root,
            P {
                rows,
                more,
                folded: folded.iter().copied().collect(),
                press,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn one(cells: Vec<Cell>, color: Option<&'static str>) -> String {
        render(vec![Spec::Row("7", cells, color)], &[], false)
    }

    fn grouped() -> Vec<Spec> {
        vec![
            Spec::Group("A", 2, 1),
            Spec::Row("1", vec![txt("a1"), txt(""), txt("")], None),
            Spec::Group("A1", 1, 2),
            Spec::Row("2", vec![txt("a2"), txt(""), txt("")], None),
            Spec::Row("3", vec![txt("a3"), txt(""), txt("")], None),
            Spec::Group("B", 1, 1),
            Spec::Row("4", vec![txt("b4"), txt(""), txt("")], None),
        ]
    }

    fn ssr(el: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(el);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn bg_20_the_column_titles_are_small_upper_case_and_muted_on_one_line() {
        let h = one(vec![txt("a"), txt("b"), txt("c")], None);
        let th = &h[h.find("<th").unwrap()..h.find("</th>").unwrap()];
        for want in [
            "text-xs",
            "uppercase",
            "text-[var(--text-muted)]",
            "whitespace-nowrap",
            "truncate",
            "title=\"Mã\"",
        ] {
            assert!(th.contains(want), "{want}: {th}");
        }
    }

    #[test]
    fn bg_21_a_cell_stays_on_one_line_and_its_title_has_the_whole_text() {
        let long = "một dòng rất dài ".repeat(10);
        let h = render(
            vec![Spec::Row(
                "1",
                vec![txt("a"), Cell::Text(long.clone()), txt("c")],
                None,
            )],
            &[],
            false,
        );
        let td = &h[h.find("<td").unwrap()..];
        assert!(
            td.contains("whitespace-nowrap") && td.contains("truncate"),
            "{h}"
        );
        assert!(h.contains(&format!("title=\"{long}\"")), "{h}");
        assert!(
            !h.contains("whitespace-normal") && !h.contains("break-words"),
            "{h}"
        );
    }

    #[test]
    fn bg_22_a_label_in_the_table_is_the_label_of_the_form() {
        #[allow(non_snake_case)]
        fn One() -> Element {
            pill(
                "Đang làm",
                Some(Rgb {
                    r: 0xf2,
                    g: 0xc9,
                    b: 0x4c,
                }),
            )
        }
        let alone = ssr(One);
        let h = one(
            vec![
                txt("a"),
                pills(vec![pl("Đang làm", Some("#f2c94c"))], 0),
                txt("c"),
            ],
            None,
        );
        assert!(h.contains(&alone), "{alone}\n{h}");
    }

    #[test]
    fn bg_23_a_person_has_a_coloured_dot_before_the_name_and_a_neutral_one_without() {
        let h = one(
            vec![
                txt("a"),
                Cell::People {
                    items: vec![pl("An", Some("#00ff00")), pl("Bình", None)],
                    hidden: 0,
                },
                txt("c"),
            ],
            None,
        );
        assert_eq!(h.matches("data-role=\"table-person\"").count(), 2, "{h}");
        assert!(h.contains("background-color:#00ff00"), "{h}");
        assert!(
            h.contains("data-neutral=\"true\"") && h.contains("bg-[var(--text-muted)]"),
            "{h}"
        );
        assert!(
            h.find("background-color:#00ff00").unwrap() < h.find(">An<").unwrap(),
            "{h}"
        );
    }

    #[test]
    fn bg_24_label_text_follows_pill_colors_and_a_pale_one_gets_an_outline() {
        let h = one(
            vec![
                txt("a"),
                pills(
                    vec![pl("tối", Some("#101010")), pl("nhạt", Some("#fdfdfd"))],
                    0,
                ),
                txt("c"),
            ],
            None,
        );
        assert!(h.contains("background-color:#101010;color:#ffffff"), "{h}");
        assert!(h.contains("background-color:#fdfdfd;color:#000000"), "{h}");
        let at = h.find("title=\"nhạt\"").unwrap();
        let pale = &h[h[..at].rfind("<span").unwrap()..at];
        assert!(pale.contains("border-[var(--text-muted)]"), "{pale}");
    }

    #[test]
    fn bg_25_a_cut_cell_shows_how_many_are_left() {
        let h = one(
            vec![txt("a"), pills(vec![pl("x", None)], 5), txt("c")],
            None,
        );
        assert!(h.contains("+5") && h.contains("5 mục nữa"), "{h}");
        let none = one(
            vec![txt("a"), pills(vec![pl("x", None)], 0), txt("c")],
            None,
        );
        assert!(!none.contains("table-more"), "{none}");
    }

    #[test]
    fn bg_26_a_row_colour_is_mixed_into_the_surface_and_no_colour_is_plain() {
        let h = one(vec![txt("a"), txt("b"), txt("c")], Some("#ffeedd"));
        let tr = &h[h
            .find("<tr style")
            .unwrap_or_else(|| h.find("<tbody").unwrap())..];
        assert!(
            tr.contains("color-mix(in srgb, #ffeedd") && tr.contains("var(--surface))"),
            "{h}"
        );
        let plain = one(vec![txt("a"), txt("b"), txt("c")], None);
        assert!(!plain.contains("color-mix"), "{plain}");
    }

    #[test]
    fn bg_27_the_mixed_row_colour_keeps_the_plain_text_readable_in_both_themes() {
        let colors = [
            "#000000", "#ffffff", "#ff0000", "#0000ff", "#ffff00", "#c9b6e4", "#a8e6cf", "#9db7f0",
            "#f2c94c", "#ff8c7a", "#7fdde9", "#8ad28a", "#f5a9d0", "#b79ae0", "#7fb2f0", "#c8c6c4",
        ];
        for c in colors {
            for look in [Look::Light, Look::Dark] {
                let pct = row_tint_pct(rgb(c), look);
                assert!(pct == TINT || pct == TINT_LOW, "{c}");
                assert!(row_tint_ok(rgb(c), look, pct), "{c} {look:?} at {pct}%");
                if pct == TINT_LOW {
                    assert!(!row_tint_ok(rgb(c), look, TINT), "{c} lowered without need");
                }
            }
        }
    }

    #[test]
    fn bg_28_the_row_carries_the_share_of_each_theme() {
        let h = one(vec![txt("a"), txt("b"), txt("c")], Some("#ff0000"));
        let l = row_tint_pct(rgb("#ff0000"), Look::Light);
        let d = row_tint_pct(rgb("#ff0000"), Look::Dark);
        assert!(
            h.contains(&format!("--tint-l:{l}%")) && h.contains(&format!("--tint-d:{d}%")),
            "{h}"
        );
        assert!(h.contains("var(--wl)") && h.contains("var(--wd)"), "{h}");
    }

    #[test]
    fn bg_29_a_group_row_spans_the_table_and_has_arrow_label_and_count() {
        let h = render(grouped(), &[], false);
        let g = &h[h.find("data-group=\"1\"").unwrap()..];
        let g = &g[..g.find("</tr>").unwrap()];
        assert!(
            g.contains("colspan=\"3\"") && g.contains("bg-[var(--surface-2)]"),
            "{g}"
        );
        assert!(g.contains('▾') && g.contains(">A<"), "{g}");
        assert!(g.contains("rounded-lg") && g.contains(">2<"), "{g}");
    }

    #[test]
    fn bg_30_a_level_two_group_is_indented() {
        let h = render(grouped(), &[], false);
        let level = |n: &str| {
            let at = h.find(&format!("data-group=\"{n}\"")).unwrap();
            let rest = &h[at..];
            rest[..rest.find("</tr>").unwrap()].to_owned()
        };
        assert!(level("2").contains("pl-6") && !level("1").contains("pl-6"));
    }

    #[test]
    fn bg_31_every_group_starts_open() {
        let h = render(grouped(), &[], false);
        assert_eq!(h.matches("aria-expanded=\"true\"").count(), 3, "{h}");
        assert_eq!(h.matches("aria-expanded=\"false\"").count(), 0);
        for r in ["a1", "a2", "a3", "b4"] {
            assert!(
                h.contains(&format!(">{r}<")) || h.contains(&format!("title=\"{r}\"")),
                "{r}"
            );
        }
    }

    #[test]
    fn bg_32_a_folded_group_hides_its_rows_and_only_them() {
        let h = render(grouped(), &[5], false);
        assert!(
            h.contains('▸') && h.matches("aria-expanded=\"false\"").count() == 1,
            "{h}"
        );
        assert!(!h.contains("title=\"b4\""), "{h}");
        assert!(
            h.contains("title=\"a1\"") && h.contains("title=\"a3\""),
            "{h}"
        );
    }

    #[test]
    fn bg_33_folding_a_big_group_hides_the_small_ones_inside_and_a_screen_drawn_again_is_open() {
        let g: Vec<Option<GroupRow>> = build(grouped()).1.group;
        let vis = |f: &[usize]| visible_rows(&g, &f.iter().copied().collect());
        assert_eq!(vis(&[]), [true; 7]);
        assert_eq!(vis(&[0]), [true, false, false, false, false, true, true]);
        assert_eq!(vis(&[2]), [true, true, true, false, false, true, true]);
        assert_eq!(vis(&[5]), [true, true, true, true, true, true, false]);
        let h = render(grouped(), &[0], false);
        assert!(
            !h.contains("data-group=\"2\"") && !h.contains("title=\"a2\""),
            "{h}"
        );
        assert!(render(grouped(), &[], false).contains("data-group=\"2\""));
    }

    #[test]
    fn bg_34_a_data_row_opens_by_its_first_cell_button_and_a_group_row_runs_nothing() {
        let h = render(grouped(), &[], true);
        assert!(
            h.contains("data-row=\"1\"") && h.contains(">a1</button>"),
            "{h}"
        );
        assert!(!h.contains("<tr tabindex"), "{h}");
        let g = &h[h.find("data-group=\"1\"").unwrap()..];
        assert!(!g[..g.find("</tr>").unwrap()].contains("data-row"), "{h}");
        assert_eq!(row_run(Some(2), "7").target, Target::Row("7".into()));
        assert_eq!(row_run(Some(2), "7").section, Some(2));
        let quiet = render(grouped(), &[], false);
        assert!(!quiet.contains(">a1</button>"), "no row command, no button");
    }

    #[test]
    fn bg_35_a_group_is_a_named_button_that_says_whether_it_is_open() {
        let h = render(grouped(), &[], true);
        assert!(
            h.contains("type=\"button\"") && h.contains("aria-expanded"),
            "{h}"
        );
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn bg_36_the_card_scrolls_sideways_and_the_first_column_stays_solid() {
        let h = render(grouped(), &[], true);
        assert!(
            h.contains("overflow-x-auto")
                && h.contains("overflow-y-auto")
                && h.contains("max-h-")
                && h.contains("max-w-full"),
            "{h}"
        );
        let colored = one(vec![txt("a"), txt("b"), txt("c")], Some("#ffeedd"));
        let td = &colored[colored.find("<tbody").unwrap()..];
        let td = &td[td.find("<td").unwrap()..];
        let td = &td[..td.find('>').unwrap()];
        let tr = &colored[colored.find("<tbody").unwrap()..];
        let tr = &tr[tr.find("<tr").unwrap()..];
        let tr = &tr[..tr.find('>').unwrap()];
        let bg = |s: &str| {
            s[s.find("background-color:").unwrap()..]
                .split('"')
                .next()
                .unwrap()
                .to_owned()
        };
        assert!(td.contains("sticky left-0"), "{td}");
        assert_eq!(bg(td), bg(tr), "same solid background");
        let none = one(vec![txt("a"), txt("b"), txt("c")], None);
        assert!(none.contains("background-color:var(--surface)"), "{none}");
        let g = &h[h.find("data-group=\"1\"").unwrap()..];
        assert!(!g[..g.find("</tr>").unwrap()].contains("sticky"), "{h}");
    }

    /// G14 v2 BG-85 (items 3, 4, 26): labels and person chips are rectangles of 8 px, not capsules; only the
    /// small colour dot stays round; the order code is not underlined.
    #[test]
    fn bg_85_labels_and_people_are_8_px_rectangles_and_the_code_is_not_underlined() {
        let h = one(
            vec![
                txt("a"),
                Cell::Pills {
                    items: vec![pl("Mới", Some("#00ff00"))],
                    hidden: 0,
                },
                Cell::People {
                    items: vec![pl("An", Some("#0000ff"))],
                    hidden: 0,
                },
            ],
            None,
        );
        assert!(h.contains("rounded-lg text-xs"), "label: {h}");
        let person = &h[h.find("data-role=\"table-person\"").unwrap()..];
        let before = &h[..h.len() - person.len()];
        assert!(
            before.rsplit('<').next().unwrap().contains("rounded-lg"),
            "{h}"
        );
        // Every round shape left is the 10 px dot.
        for part in h.split("rounded-full").skip(1) {
            let tag = h[..h.len() - part.len()].rsplit('<').next().unwrap();
            assert!(tag.contains("h-2.5 w-2.5"), "only a dot is round: {tag}");
        }
        let pressed = render(grouped(), &[], true);
        let code = &pressed[pressed
            .find("<button class=\"rounded-lg text-left")
            .unwrap()..];
        assert!(
            !code[..code.find('>').unwrap()].contains("underline"),
            "{code}"
        );
        assert!(pressed.contains("cursor-pointer"), "{pressed}");
    }

    #[test]
    fn bg_37_both_themes_define_the_shares_and_the_colours_used_here() {
        let block = |name: &str| {
            let at = CSS.find(&format!("{name} {{")).unwrap();
            let rest = &CSS[at..];
            rest[..rest.find('}').unwrap()].to_owned()
        };
        let (dark, light) = (block(".theme-dark"), block(".theme-light"));
        assert!(
            dark.contains("--wl: 0") && dark.contains("--wd: 1"),
            "{dark}"
        );
        assert!(
            light.contains("--wl: 1") && light.contains("--wd: 0"),
            "{light}"
        );
        for (b, (surface, text)) in [(dark, DARK), (light, LIGHT)] {
            assert!(b.contains(&format!("--surface: {}", hex(surface))), "{b}");
            assert!(b.contains(&format!("--text: {}", hex(text))), "{b}");
        }
        for class in [
            "max-w-[24rem]",
            "pl-6",
            "sticky",
            "uppercase",
            "overflow-x-auto",
        ] {
            assert!(
                CSS.contains(&class.replace('[', "\\[").replace(']', "\\]")) || CSS.contains(class),
                "{class}"
            );
        }
    }

    #[derive(Props, Clone, PartialEq)]
    struct PickP {
        rows: Vec<Vec<String>>,
        more: More,
        chosen: Vec<String>,
        loading: bool,
    }

    #[allow(non_snake_case)]
    fn PickRoot(p: PickP) -> Element {
        let pick = Pick {
            ids: use_signal(|| p.chosen.iter().cloned().collect()),
            anchor: use_signal(|| None),
        };
        rsx! {
            RichTable {
                columns: vec!["Mã".to_owned(), "Trạng thái".to_owned(), "Người".to_owned()],
                rows: p.rows,
                more: p.more,
                pick,
                loading: p.loading,
            }
        }
    }

    fn render_pick(chosen: &[&str], loading: bool) -> String {
        let (rows, more) = build(vec![
            Spec::Row("1", vec![txt("A-1"), txt("x"), txt("y")], None),
            Spec::Row("2", vec![txt("A-2"), txt("x"), txt("y")], None),
            Spec::Row("3", vec![txt("A-3"), txt("x"), txt("y")], None),
        ]);
        let mut dom = VirtualDom::new_with_props(
            PickRoot,
            PickP {
                rows,
                more,
                chosen: chosen.iter().map(|s| (*s).to_owned()).collect(),
                loading,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-151: every data row has a round check box, hidden until the row is hovered, and shown on every row
    /// once something is chosen; the header one is mixed when only some are chosen; a chosen row is marked;
    /// "Đang tải…" shows under the rows while a page loads.
    #[test]
    fn bg_151_circles_and_loading() {
        let h = render_pick(&[], false);
        assert_eq!(h.matches("data-role=\"orders-select\"").count(), 3, "{h}");
        assert!(h.contains("opacity-0 group-hover:opacity-100"), "{h}");
        assert!(h.contains("aria-checked=\"false\""), "{h}");
        assert!(
            !h.contains("data-selected") && !h.contains("orders-loading-more"),
            "{h}"
        );
        let h = render_pick(&["2"], true);
        assert_eq!(h.matches("data-selected=\"true\"").count(), 1, "{h}");
        assert!(h.contains("aria-checked=\"mixed\""), "the header: {h}");
        assert!(
            !h.contains("opacity-0 group-hover:opacity-100"),
            "every circle shows: {h}"
        );
        assert!(
            h.contains("orders-loading-more") && h.contains("Đang tải…"),
            "{h}"
        );
        let h = render_pick(&["1", "2", "3"], false);
        assert_eq!(h.matches("data-selected=\"true\"").count(), 3, "{h}");
        assert!(h.contains("data-role=\"orders-select-all\""), "{h}");
    }
}
