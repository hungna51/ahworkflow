//! G21: every table of the store, to look at: how they hang together, their rows and columns.

use ahw_core::plugin_kho_dl::{
    Joint, TABLES as TOOL, TableColumns, TableName, TablePage, Tables as All, ask, cell, got,
};
use ahw_core::plugin_kho_du::{PAGE, text};
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::plugin_dl::{BLUE, GREEN, Part, RUST, To, branch, pill, use_last};
use crate::plugin_kho::BOX;
use crate::plugin_kho_bang::{Note, Pager, use_settled_text};
use crate::plugin_kho_don::{HEAD, PLAIN_TAG, TD};
use crate::plugin_kho_muc::thousands;
use crate::strings::t;

/// The groups of tables: name, colour, title.
const GROUPS: [(&str, &str, &str); 4] = [
    ("don", GREEN, "dl.g_orders"),
    ("tri_thuc", BLUE, "dl.g_known"),
    ("gia", BLUE, "dl.g_prices"),
    ("bang_chung", RUST, "dl.g_proof"),
];

/// Every table with its rows, and what hangs on what.
pub(crate) fn all_tables() -> Value {
    ask(TOOL, json!({ "hanh_dong": "ds" }))
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Tables {
    /// Empty: the diagram.
    name: Signal<String>,
    /// Rows, columns, links.
    view: Signal<usize>,
    typed: Signal<String>,
    find: Signal<String>,
    from: Signal<u64>,
}

impl Tables {
    pub fn hook() -> Tables {
        let mut s = Tables {
            name: use_signal(String::new),
            view: use_signal(|| 0),
            typed: use_signal(String::new),
            find: use_signal(String::new),
            from: use_signal(|| 0),
        };
        use_settled_text(
            s.typed,
            use_callback(move |now: String| {
                if *s.find.peek() != now {
                    s.find.set(now);
                    s.from.set(0);
                }
            }),
        );
        s
    }

    pub fn open(&mut self, name: String) {
        if name.is_empty() {
            self.view.set(0);
        }
        self.name.set(name);
        self.typed.set(String::new());
        self.find.set(String::new());
        self.from.set(0);
    }

    fn page(self) -> Value {
        let a = json!({ "hanh_dong": "doc", "bang": *self.name.read(), "loc": self.find.read().trim(), "tu": (self.from)(), "gioi_han": PAGE });
        ask(TOOL, a)
    }

    fn columns(self) -> Value {
        ask(
            TOOL,
            json!({ "hanh_dong": "cot", "bang": *self.name.read() }),
        )
    }

    pub fn wanted(self) -> Vec<Value> {
        let mut all = vec![all_tables()];
        if !self.name.read().is_empty() {
            all.push(self.columns());
            if (self.view)() == 0 {
                all.push(self.page());
            }
        }
        all
    }
}

#[component]
pub(crate) fn TablesView(state: Tables, part: Part) -> Element {
    let mut state = state;
    let data = part.talk.data.read();
    let all = got::<All>(&data, &all_tables());
    drop(data);
    let settled = part.talk.settled;
    let open = use_callback(move |name: String| state.open(name));
    let Some(all) = all else {
        return rsx! {
            if settled {
                Note { words: t("kho.ask_failed"), on_retry: part.talk.again }
            } else {
                Note { words: t("plugintab.loading"), loading: true }
            }
        };
    };
    let name = (state.name)();
    let line = |b: &TableName, color| {
        let to = b.bang.clone();
        let pick = Callback::new(move |()| open.call(to.clone()));
        let on = b.bang == name;
        branch(
            color,
            &b.ten,
            Some(b.so_dong),
            on,
            None,
            Some(b.bang.clone()),
            pick,
        )
    };
    let to_map = Callback::new(move |()| open.call(String::new()));
    rsx! {
        div { class: "kt-b3 kd-hai",
            nav { class: "kt-nav", "aria-label": t("dl.tables"), "data-role": "dl-cay-bang",
                {branch(BLUE, t("dl.table_map"), None, name.is_empty(), None, None, to_map)}
                for (group, color, title) in GROUPS {
                    if all.bang.iter().any(|b| b.nhom == group) {
                        h4 { class: "kd-nhom", {t(title)} }
                        for b in all.bang.iter().filter(|b| b.nhom == group) {
                            {line(b, color)}
                        }
                    }
                }
            }
            div { class: "kd-giua",
                if name.is_empty() {
                    {picture(&all, open)}
                } else {
                    OneTable { state, part, all: all.clone(), open }
                }
            }
        }
    }
}

#[component]
fn OneTable(state: Tables, part: Part, all: All, open: Callback<String>) -> Element {
    let mut state = state;
    let name = (state.name)();
    let data = part.talk.data.read();
    let columns = got::<TableColumns>(&data, &state.columns());
    let page = got::<TablePage>(&data, &state.page());
    drop(data);
    let page = use_last(page.map(|p| (name.clone(), p)))
        .filter(|p| p.0 == name)
        .map(|p| p.1);
    let this = all.table(&name).cloned().unwrap_or_default();
    let view = (state.view)();
    let label = |bang: &str| all.table(bang).map_or(bang.to_owned(), |b| b.ten.clone());
    let link = |bang: &str| {
        let to = bang.to_owned();
        rsx! { button { class: "kt-lien", r#type: "button", onclick: move |_| open.call(to.clone()), {label(bang)} } }
    };
    let turn = |i: usize| Callback::new(move |()| state.view.set(i));
    let waits = rsx! {
        if part.talk.settled {
            Note { words: t("kho.ask_failed"), on_retry: part.talk.again }
        } else {
            Note { words: t("plugintab.loading"), loading: true }
        }
    };
    let many = columns.as_ref().map(|c| c.cot.len());
    let filtered = !state.find.read().trim().is_empty();
    rsx! {
        div { class: "flex shrink-0 flex-wrap items-center gap-2",
            h3 { class: "text-[17px] font-semibold", {this.ten.clone()} }
            code { {name.clone()} }
            span { class: "text-[var(--text-muted)]",
                {thousands(this.so_dong)} " " {t("dl.rows_word")}
                if let Some(n) = many {
                    " · {n} " {t("dl.columns_word")}
                }
            }
            span { class: format!("{PLAIN_TAG} ml-auto"), {t("dl.read_only")} }
        }
        div { class: "kd-phan", role: "group", "aria-label": t("dl.how_to_see"),
            {pill("dl.t_rows", view == 0, turn(0))}
            {pill("dl.t_columns", view == 1, turn(1))}
            {pill("dl.t_links", view == 2, turn(2))}
        }
        if view == 0 {
            div { class: "flex shrink-0 flex-wrap items-center gap-2",
                div { class: "w-[300px] max-w-full",
                    input {
                        class: BOX,
                        r#type: "search",
                        "data-role": "dl-loc-bang",
                        "aria-label": t("dl.table_find"),
                        placeholder: t("dl.table_find"),
                        value: (state.typed)(),
                        oninput: move |e| state.typed.set(e.value()),
                    }
                }
                if let Some(p) = page.as_ref().filter(|_| filtered) {
                    span { class: "text-[var(--text-muted)]", role: "status", {thousands(p.tong)} " " {t("dl.rows_match")} }
                }
            }
            if let Some(p) = page {
                {rows(&p, this.so_dong == 0, part.go)}
                Pager { from: (state.from)(), shown: p.dong.len(), total: p.tong, turn: move |to| state.from.set(to) }
            } else {
                {waits}
            }
        } else if let Some(c) = columns {
            if view == 1 {
                div { class: "kd-bang kd-cuon",
                    table { class: "w-full border-collapse", "data-role": "dl-cot",
                        thead {
                            tr {
                                th { class: HEAD, scope: "col", {t("dl.c_column")} }
                                th { class: HEAD, scope: "col", {t("dl.c_in_store")} }
                                th { class: HEAD, scope: "col", {t("dl.c_kind")} }
                                th { class: HEAD, scope: "col", {t("dl.c_role")} }
                                th { class: format!("{HEAD} kd-phai"), scope: "col", {t("dl.c_blank")} }
                            }
                        }
                        tbody {
                            for one in c.cot.iter() {
                                tr { key: "{one.cot}",
                                    td { class: TD, b { {if one.ten.is_empty() { one.cot.clone() } else { one.ten.clone() }} } }
                                    td { class: TD, code { {one.cot.clone()} } }
                                    td { class: TD, code { {one.kieu.to_lowercase()} } }
                                    td { class: TD,
                                        if one.khoa {
                                            {t("dl.key")}
                                        }
                                        if one.khoa && one.noi.is_some() {
                                            " · "
                                        }
                                        if let Some(to) = &one.noi {
                                            {t("dl.linked_to")} " " {link(&to.bang)}
                                        }
                                    }
                                    td { class: format!("{TD} kd-phai"), {thousands(one.trong)} }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "kd-bang kd-cuon",
                    table { class: "w-full border-collapse", "data-role": "dl-noi",
                        thead {
                            tr {
                                th { class: HEAD, scope: "col", {t("dl.c_way")} }
                                th { class: HEAD, scope: "col", {t("dl.c_table")} }
                                th { class: HEAD, scope: "col", {t("dl.c_through")} }
                            }
                        }
                        tbody {
                            if c.toi.is_empty() && c.den.is_empty() {
                                tr { td { class: format!("{TD} text-[var(--text-muted)]"), colspan: "3", {t("dl.no_links")} } }
                            }
                            for (i, (way, bang, j)) in ways(&c).into_iter().enumerate() {
                                tr { key: "{i}",
                                    td { class: TD, {t(way)} }
                                    td { class: TD, {link(bang)} }
                                    td { class: TD, code { {j.cot.clone()} } }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            {waits}
        }
    }
}

/// The links of a table: which way, the other table, through what.
fn ways(c: &TableColumns) -> Vec<(&'static str, &str, &Joint)> {
    let to = c.toi.iter().map(|j| ("dl.points_at", j.den.as_str(), j));
    let from = c.den.iter().map(|j| ("dl.pointed_at", j.tu.as_str(), j));
    to.chain(from).collect()
}

fn rows(p: &TablePage, no_rows: bool, go: Callback<To>) -> Element {
    let right: Vec<bool> = p.cot.iter().map(|c| c.is_number()).collect();
    rsx! {
        div { class: "kd-bang kd-cuon", tabindex: "0", "aria-label": t("dl.t_rows"),
            table { class: "w-full border-collapse", "data-role": "dl-dong",
                thead {
                    tr {
                        for (i, c) in p.cot.iter().enumerate() {
                            th { key: "{c.cot}", class: if right[i] { format!("{HEAD} kd-phai") } else { HEAD.to_owned() }, scope: "col",
                                {if c.ten.is_empty() { c.cot.clone() } else { c.ten.clone() }}
                                code { class: "block",
                                    if !c.ten.is_empty() {
                                        "{c.cot} · "
                                    }
                                    {c.kieu.to_lowercase()}
                                }
                            }
                        }
                    }
                }
                tbody {
                    if p.dong.is_empty() {
                        tr { td { class: format!("{TD} text-[var(--text-muted)]"), colspan: "{p.cot.len()}", {t(if no_rows { "dl.table_empty" } else { "dl.no_row" })} } }
                    }
                    for (n, row) in p.dong.iter().enumerate() {
                        tr { key: "{n}",
                            for (i, c) in p.cot.iter().enumerate() {
                                {one_cell(&c.cot, row.get(i).unwrap_or(&Value::Null), right[i], go)}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn one_cell(column: &str, v: &Value, right: bool, go: Callback<To>) -> Element {
    let words = cell(column, v);
    let class = if right { "kd-phai kd-dai" } else { "kd-dai" };
    let id = (column == "id_don" && !v.is_null()).then(|| v.clone());
    rsx! {
        td { class: format!("{TD} {class}"), title: text(v),
            if words.is_empty() {
                span { class: "text-[var(--text-muted)]", {t("dl.blank")} }
            } else if let Some(id) = id {
                button { class: "kt-lien", r#type: "button", title: t("dl.open_order"), onclick: move |_| go.call(To::Order(id.clone())), {words} }
            } else {
                {words}
            }
        }
    }
}

/// Where the tables stand on the diagram: name, x, y, and whether orders share it.
const BOXES: [(&str, i32, i32, bool); 16] = [
    ("khach", 10, 204, true),
    ("don", 246, 204, false),
    ("tam", 486, 14, false),
    ("tep", 486, 90, false),
    ("chat", 486, 166, false),
    ("don_kho", 486, 242, false),
    ("quan_he", 486, 318, false),
    ("vector", 486, 394, false),
    ("vat_lieu", 726, 14, true),
    ("tam_cong_doan", 726, 90, false),
    ("tam_hinh", 726, 166, false),
    ("gia_tam", 726, 242, false),
    ("lo_gan_be", 726, 318, false),
    ("trang", 726, 394, false),
    ("cong_doan", 966, 90, true),
    ("khuon", 966, 318, true),
];
/// The lines between them, from the left to the right.
const LINES: [(&str, &str); 15] = [
    ("don", "tam"),
    ("don", "tep"),
    ("don", "chat"),
    ("don", "don_kho"),
    ("don", "quan_he"),
    ("don", "vector"),
    ("tam", "vat_lieu"),
    ("tam", "tam_cong_doan"),
    ("tam", "tam_hinh"),
    ("tam", "gia_tam"),
    ("tam", "lo_gan_be"),
    ("vector", "trang"),
    ("tam_cong_doan", "cong_doan"),
    ("lo_gan_be", "khuon"),
    ("don", "khach"),
];

/// The lines whose link the store has, as paths.
fn paths(all: &All) -> Vec<String> {
    let at = |name: &str| {
        BOXES
            .iter()
            .find(|b| b.0 == name && all.table(name).is_some())
    };
    (LINES.iter())
        .filter(|(a, b)| all.linked(a, b) || all.linked(b, a))
        .filter_map(|(a, b)| Some((at(a)?, at(b)?)))
        .map(|(a, b)| {
            let (y1, y2) = (a.2 + 26, b.2 + 26);
            if b.1 < a.1 {
                return format!("M{} {y1}L{} {y2}", a.1, b.1 + 176);
            }
            let (x1, x2) = (a.1 + 176, b.1);
            format!("M{x1} {y1}C{} {y1} {} {y2} {x2} {y2}", x1 + 34, x2 - 34)
        })
        .collect()
}

fn picture(all: &All, open: Callback<String>) -> Element {
    let boxes = (BOXES.iter()).filter_map(|b| Some((b, all.table(b.0)?)));
    rsx! {
        p { class: "text-[var(--text-muted)]", {t("dl.map_about")} }
        div { class: "kd-bang",
            svg { class: "kd-sd", style: "min-width: 740px", "viewBox": "0 0 1152 460", role: "group", "aria-label": t("dl.map_label"), "data-role": "dl-so-do-bang",
                defs {
                    marker { id: "kd-mt1", "viewBox": "0 0 8 8", "refX": "7", "refY": "4", "markerWidth": "7", "markerHeight": "7", orient: "auto",
                        path { class: "kd-dau", d: "M0 0 8 4 0 8" }
                    }
                }
                for d in paths(all) {
                    path { key: "{d}", "marker-end": "url(#kd-mt1)", d }
                }
                for ((name, x, y, shared), b) in boxes {
                    g {
                        key: "{name}",
                        class: if *shared { "kd-nut kd-chung" } else { "kd-nut" },
                        role: "button",
                        tabindex: "0",
                        "data-role": "dl-hop-{name}",
                        "aria-label": "{t(\"dl.open_table\")} {b.ten}",
                        onclick: move |_| open.call((*name).to_owned()),
                        onkeydown: move |e: KeyboardEvent| {
                            if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                                e.prevent_default();
                                open.call((*name).to_owned());
                            }
                        },
                        rect { x: "{x}", y: "{y}", width: "176", height: "52", rx: "9" }
                        text { x: "{x + 12}", y: "{y + 22}", {b.ten.clone()} }
                        text { class: "kd-p", x: "{x + 12}", y: "{y + 40}", "{name} · {thousands(b.so_dong)} {t(\"dl.rows_word\")}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> All {
        serde_json::from_value(json!({
            "bang": [{ "bang": "don", "ten": "Đơn", "nhom": "don", "so_dong": 3 },
                { "bang": "tam", "ten": "Tấm", "nhom": "don", "so_dong": 9 },
                { "bang": "khach", "ten": "Công ty", "nhom": "tri_thuc", "so_dong": 2 },
                { "bang": "vat_lieu", "ten": "Vật liệu", "nhom": "tri_thuc", "so_dong": 1 }],
            "noi": [{ "tu": "tam", "cot": "id_don", "den": "don", "cot_den": "id" },
                { "tu": "don", "cot": "khach_ma", "den": "khach", "cot_den": "ma_id" }]
        }))
        .unwrap()
    }

    /// A line stands for a link the store has, and only between tables it has.
    #[test]
    fn the_diagram_draws_the_links_of_the_store() {
        assert_eq!(
            paths(&all()),
            ["M422 230C456 230 452 40 486 40", "M246 230L186 230"]
        );
    }

    #[test]
    fn every_line_of_the_diagram_is_between_boxes() {
        for (a, b) in LINES {
            assert!(BOXES.iter().any(|x| x.0 == a), "{a}");
            assert!(BOXES.iter().any(|x| x.0 == b), "{b}");
        }
    }
}
