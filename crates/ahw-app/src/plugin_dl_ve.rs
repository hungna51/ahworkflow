//! G21: the drawings of the data store: the way a record goes to become numbers, and the way an
//! order goes into the store.

use ahw_core::plugin_kho_dl::{Similar, Tables, Whole, got, same, shown};
use ahw_core::quy_trinh::so_do::Dir;
use dioxus::prelude::*;
use serde_json::Value;

use crate::plugin_dl::{KnowLink, Known, Part, TABLES, To, VECTORS, Ways};
use crate::plugin_dl_bang::all_tables;
use crate::plugin_kho_bang::Note;
use crate::plugin_kho_don::{HEAD, TD};
use crate::plugin_kho_muc::thousands;
use crate::quy_trinh::trang::Page;
use crate::strings::t;

/// How a collection is prepared: where it comes from, then the steps.
type Prepared = (&'static str, &'static [(&'static str, &'static str)]);

const SHEETS: &[(&str, &str)] = &[
    ("Chia loại", "bản vẽ, vẽ tay, email"),
    ("AI đọc chữ", "vật liệu, dày, khổ"),
    ("Cắt vùng hình", "bỏ khung và lề"),
];

fn prepared(set: &str) -> Prepared {
    match set {
        "anh" => (
            "Ảnh trong Teams",
            &[
                ("Chia loại", "bản vẽ, màn hình"),
                ("AI đọc chữ", "vật liệu, dày, khổ"),
                ("Cắt vùng hình", "bỏ khung và lề"),
            ],
        ),
        "chat" => (
            "Tin nhắn Teams",
            &[
                ("Gộp tin", "liền nhau, cùng chuyện"),
                ("Lấy chữ", "của các tin đó"),
            ],
        ),
        "mo_ta" => (
            "Đơn trong kho",
            &[
                ("Lấy số liệu", "vật liệu, dày, khổ"),
                ("Lấy yêu cầu", "gia công, 注意"),
                ("Ghép một câu", "mô tả cả đơn"),
            ],
        ),
        _ => ("Tệp khách gửi", SHEETS),
    }
}

/// The layers of a drawing: name, what is in it, where it goes (`a` the picture, `c` the words,
/// `h` the shape, `s` the numbers), and how it is kept.
const LAYERS: [(&str, &str, &str, &str); 5] = [
    (
        "Biên dạng, lỗ",
        "đường cắt, lỗ",
        "ahs",
        "Ảnh và hình học. Khổ, số lỗ, đường kính ghi thành số",
    ),
    (
        "Đường bẻ",
        "tách riêng",
        "as",
        "Vẽ nét đứt trong ảnh. Số đường, chiều dài, góc ghi thành số",
    ),
    (
        "Đường kích thước",
        "giá trị đo",
        "s",
        "Bỏ khỏi ảnh cho đỡ rối. Giá trị đo vẫn giữ thành số",
    ),
    (
        "Ghi chú, khung tên",
        "chữ trong tệp",
        "c",
        "Đọc chữ thẳng từ tệp, không cần AI nhìn ảnh",
    ),
    (
        "Vật liệu, độ dày",
        "đọc từ ghi chú, CSV",
        "s",
        "Đưa về mã Z của Kho tri thức rồi lọc đúng từng số",
    ),
];

/// One box with its name and a line below it.
#[derive(Clone, Copy)]
struct At {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn at(x: i32, y: i32, w: i32, h: i32) -> At {
    At { x, y, w, h }
}

fn boxed(b: At, name: &str, under: &str, class: &str) -> Element {
    let (x, y) = (b.x + b.w / 2, b.y + b.h / 2);
    rsx! {
        g { class: class.to_owned(),
            rect { x: "{b.x}", y: "{b.y}", width: "{b.w}", height: "{b.h}", rx: "9" }
            text { x: "{x}", y: "{y - 4}", {name.to_owned()} }
            text { class: "kd-p", x: "{x}", y: "{y + 15}", {under.to_owned()} }
        }
    }
}

fn line(d: &str, class: &str) -> Element {
    rsx! { path { class: class.to_owned(), "marker-end": "url(#kd-mt2)", d: d.to_owned() } }
}

/// The dashed frame that shows the inside of a box above it.
fn frame(b: At, to: &str) -> Element {
    rsx! {
        rect { class: "kd-pt", x: "{b.x}", y: "{b.y}", width: "{b.w}", height: "{b.h}", rx: "10" }
        path { class: "kd-pt", d: to.to_owned() }
    }
}

fn arrow() -> Element {
    rsx! {
        defs {
            marker { id: "kd-mt2", "viewBox": "0 0 8 8", "refX": "7", "refY": "4", "markerWidth": "7", "markerHeight": "7", orient: "auto",
                path { class: "kd-dau2", d: "M0 0 8 4 0 8" }
            }
        }
    }
}

/// A part of a likeness as it stands in its box.
fn part_of(v: &Value) -> String {
    if v.is_null() {
        "chưa có".into()
    } else {
        shown(v)
    }
}

fn equal(v: &Value) -> String {
    match same(v) {
        Some(true) => "trùng".into(),
        Some(false) => "khác".into(),
        None => "chưa có".into(),
    }
}

fn nearest(first: Option<&Similar>) -> String {
    first.map_or_else(
        || "chưa có bản ghi giống".into(),
        |f| format!("gần nhất: {}%", f.percent()),
    )
}

/// The first numbers of a vector as eight squares, the larger the darker.
fn squares(y: i32, v: &[f64]) -> Element {
    let words = match v {
        [a, b, ..] => format!("[{a:.3}; {b:.3}; …]").replace('.', ","),
        _ => "768 số".into(),
    };
    rsx! {
        g { class: "kd-dai8",
            for i in 0..8i32 {
                rect {
                    key: "{i}",
                    x: "{497 + i * 13}",
                    y: "{y - 31}",
                    width: "12",
                    height: "14",
                    style: "fill-opacity: {v.get(i as usize).map_or(0.0, |n| (0.15 + n.abs() * 15.0).min(1.0)):.2}",
                }
            }
            text { class: "kd-p", x: "548", y: "{y + 20}", {words} }
        }
    }
}

/// The way of a page, a picture, a piece of chat or an order.
pub(crate) fn way(set: &str, w: &Whole, first: Option<&Similar>) -> Element {
    let (from, steps) = prepared(set);
    let r = &w.ban_ghi;
    let name = if r.ten.is_empty() || r.ten.chars().count() > 18 {
        &r.ma
    } else {
        &r.ten
    };
    let why = first.map(|f| f.vi_sao.clone()).unwrap_or_default();
    let mut parts = vec![
        ("Chữ", part_of(&why.chu)),
        ("Vật liệu", equal(&why.vat_lieu)),
        ("Độ dày", equal(&why.do_day)),
    ];
    if r.anh {
        parts.insert(0, ("Hình", part_of(&why.hinh)));
    }
    let n = steps.len() as i32;
    let wide = if n == 3 { 152 } else { 200 };
    let gap = (530 - n * wide) / (n - 1);
    let many = parts.len() as i32;
    let small = (256 - (many - 1) * 8) / many;
    let new = if r.anh {
        "ảnh, PDF hoặc chữ"
    } else {
        "câu chữ"
    };
    rsx! {
        svg {
            class: "kd-sd kd-ed",
            "viewBox": "0 0 910 462",
            role: "img",
            "data-role": "dl-duong-di",
            "aria-label": "Đường đi từ trái sang phải: {from} và đơn mới cần tìm cùng qua bước chuẩn bị và mô hình embedding thành dãy 768 số; dãy của tệp cũ lưu vào kho vector; so giống ghép thêm số thật của tấm rồi ra các đơn gần nhất",
            {arrow()}
            {frame(at(10, 332, 570, 118), "M170 222 10 340M304 222 580 340")}
            {frame(at(618, 332, 282, 118), "M762 306 618 340M900 306 900 340")}
            for d in ["M138 70H168", "M138 192H168", "M304 131H334", "M482 70H616", "M482 192H760", "M744 70H760"] {
                {line(d, "")}
            }
            {line("M744 276H760", "kd-g")}
            {boxed(at(10, 40, 128, 60), from, name, "")}
            {boxed(at(10, 162, 128, 60), "Đơn mới cần tìm", new, "")}
            {boxed(at(170, 40, 134, 182), "Chuẩn bị", &format!("{n} bước, xem dưới"), "")}
            {boxed(at(336, 40, 146, 182), "Embedding Model", "gemini-embedding-2", "kd-mh")}
            {squares(70, &w.vec)}
            {squares(192, &[])}
            {boxed(at(618, 40, 126, 60), "Kho vector", "DuckDB", "kd-khoo")}
            {boxed(at(618, 246, 126, 60), "Số thật của tấm", "DuckDB", "kd-khoo")}
            {boxed(at(762, 40, 138, 266), "So giống", &nearest(first), "")}
            text { class: "kd-p kd-t", x: "26", y: "356", "Bên trong \"Chuẩn bị\"" }
            for (i, (a, b)) in (0..).zip(steps.iter()) {
                {boxed(at(30 + i * (wide + gap), 372, wide, 60), a, b, "")}
                if i > 0 {
                    {line(&format!("M{} 402H{}", 30 + i * (wide + gap) - gap, 28 + i * (wide + gap)), "")}
                }
            }
            text { class: "kd-p kd-t", x: "631", y: "356", "Bên trong \"So giống\"" }
            for (i, (a, b)) in (0..).zip(parts.iter()) {
                {boxed(at(631 + i * (small + 8), 372, small, 60), a, b, "")}
            }
        }
    }
}

/// How a line that carries `kind` looks: lit when the chosen layer goes there.
fn lit(kind: &str, on: bool, layer: Option<usize>) -> &'static str {
    // The picture and the words go through Gemini, which may be off.
    if !on && (kind == "a" || kind == "c") {
        return "kd-mo";
    }
    match layer {
        None => "",
        Some(l) if kind.chars().any(|k| LAYERS[l].2.contains(k)) => "kd-sang",
        Some(_) => "kd-mo",
    }
}

fn toggle(mut layer: Signal<Option<usize>>, i: usize) {
    let now = layer();
    layer.set((now != Some(i)).then_some(i));
}

/// The way of a drawing: five layers, each to where it is worked on.
pub(crate) fn cad_way(first: Option<&Similar>, on: bool, layer: Signal<Option<usize>>) -> Element {
    let chosen = layer();
    let k = |kind: &str| lit(kind, on, chosen);
    let why = first.map(|f| f.vi_sao.clone()).unwrap_or_default();
    let off = |words: String| {
        if on { words } else { "chưa bật".into() }
    };
    let parts = [
        ("Ảnh", off(part_of(&why.hinh))),
        ("Hình học", part_of(&why.hinh_hoc)),
        ("Chữ", off(part_of(&why.chu))),
        ("Vật liệu", equal(&why.vat_lieu)),
        ("Độ dày", equal(&why.do_day)),
    ];
    let heads = [
        (85, "1. Trong tệp CAD"),
        (260, "2. Chuẩn hóa"),
        (450, "3. Tạo dãy số"),
        (646, "4. Lưu"),
        (831, "5. Dùng"),
    ];
    let lines = [
        ("M324 60H370", "a", false),
        ("M324 138H370", "c", false),
        ("M324 216H370", "h", false),
        ("M324 303H574", "s", true),
        ("M528 60H574", "a", false),
        ("M528 138H574", "c", false),
        ("M528 216H574", "h", false),
        ("M716 138H760", "ach", false),
        ("M716 303H760", "s", true),
    ];
    let inside = [
        ("Đổi sang DXF", "DWG và JWW"),
        ("Tách lớp", "5 lớp ở trên"),
        ("Tách từng tấm", "mỗi tấm một dòng"),
        ("Về mm", "tỉ lệ 1:1"),
    ];
    rsx! {
        svg {
            class: "kd-sd kd-ed",
            "viewBox": "0 0 910 470",
            role: "group",
            "data-role": "dl-duong-cad",
            "aria-label": "Quy trình tệp CAD từ trái sang phải: năm lớp trong tệp được chuẩn hóa, rồi vẽ thành ảnh, lấy chữ, tính hình học và ghi số thật, cùng lưu trong DuckDB để so giống",
            {arrow()}
            for (x, words) in heads {
                text { class: "kd-p", x: "{x}", y: "16", {words} }
            }
            {frame(at(10, 350, 530, 110), "M196 330 10 358M324 330 540 358")}
            {frame(at(556, 350, 344, 110), "M762 330 556 358M900 330 900 358")}
            for i in 0..5usize {
                {line(&format!("M160 {}H194", 55 + 62 * i), match chosen { None => "", Some(l) if l == i => "kd-sang", Some(_) => "kd-mo" })}
            }
            for (d, kind, real) in lines {
                {line(d, &format!("{} {}", if real { "kd-g" } else { "" }, k(kind)))}
            }
            for (i, one) in LAYERS.iter().enumerate() {
                g {
                    class: "kd-lop",
                    role: "button",
                    tabindex: "0",
                    "aria-pressed": (chosen == Some(i)).to_string(),
                    onclick: move |_| toggle(layer, i),
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                            e.prevent_default();
                            toggle(layer, i);
                        }
                    },
                    {boxed(at(10, 30 + 62 * i as i32, 150, 50), one.0, one.1, "")}
                }
            }
            {boxed(at(196, 30, 128, 298), "Chuẩn hóa CAD", "4 bước, xem dưới", "")}
            {boxed(at(372, 30, 156, 60), "Vẽ thành ảnh", "gemini-embedding-2", &format!("kd-mh {}", k("a")))}
            {boxed(at(372, 108, 156, 60), "Chữ", "gemini-embedding-2", &format!("kd-mh {}", k("c")))}
            {boxed(at(372, 186, 156, 60), "Hình học", "Hu, Fourier, tự tính", k("h"))}
            {boxed(at(576, 30, 140, 216), "Kho vector", if on { "DuckDB, 3 dãy" } else { "DuckDB, 1 dãy" }, &format!("kd-khoo {}", k("ach")))}
            {boxed(at(576, 276, 140, 52), "Số thật của tấm", "DuckDB", &format!("kd-khoo {}", k("s")))}
            {boxed(at(762, 30, 138, 298), "So giống", &nearest(first), "")}
            text { class: "kd-p kd-t", x: "24", y: "373", "Bên trong \"Chuẩn hóa CAD\"" }
            for (i, (a, b)) in (0..).zip(inside) {
                {boxed(at(24 + i * 129, 388, 114, 56), a, b, "")}
                if i > 0 {
                    {line(&format!("M{} 416H{}", 9 + i * 129, 23 + i * 129), "")}
                }
            }
            text { class: "kd-p kd-t", x: "570", y: "373", "Bên trong \"So giống\"" }
            for (i, (a, b)) in (0..).zip(parts.iter()) {
                {boxed(at(566 + i * 66, 388, 62, 56), a, b, "")}
            }
        }
    }
}

/// The same layers as rows, which name what the drawing shows by lines.
pub(crate) fn layers(layer: Signal<Option<usize>>) -> Element {
    let heads = [
        "dl.k_layer",
        "dl.k_picture",
        "dl.k_words",
        "dl.k_shape",
        "dl.k_numbers",
        "dl.k_kept",
    ];
    rsx! {
        h4 { class: "kd-h4", {t("dl.layers_go")} }
        div { class: "kd-bang",
            table { class: "w-full border-collapse", "data-role": "dl-lop",
                thead {
                    tr {
                        for h in heads {
                            th { class: HEAD, scope: "col", {t(h)} }
                        }
                    }
                }
                tbody {
                    for (i, one) in LAYERS.iter().enumerate() {
                        tr {
                            class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                            "aria-current": (layer() == Some(i)).then_some("true"),
                            onclick: move |_| toggle(layer, i),
                            td { class: format!("{TD} whitespace-nowrap"), button { class: "kt-lien", r#type: "button", {one.0} } }
                            for k in ['a', 'c', 'h', 's'] {
                                td { class: TD,
                                    if one.2.contains(k) {
                                        {t("dl.yes")}
                                    } else {
                                        span { class: "text-[var(--text-muted)]", {t("dl.no")} }
                                    }
                                }
                            }
                            td { class: TD, {one.3} }
                        }
                    }
                }
            }
        }
    }
}

/// The way of an order into the store: x, y, width, name, line below.
const WAY: [(i32, i32, i32, &str, &str); 6] = [
    (16, 62, 170, "Đơn hoàn thành", "Teams, SharePoint"),
    (230, 62, 170, "Check hằng ngày", "Đạt mới cho vào kho"),
    (
        456,
        20,
        200,
        "DuckDB trên máy chủ",
        "Đơn, tấm, tin nhắn, lỗi",
    ),
    (456, 104, 200, "KhoDon trên máy chủ", "Tệp của đơn"),
    (734, 20, 208, "AHW và AI", "Xem, tra cứu, làm đơn mới"),
    (
        734,
        104,
        208,
        "Bản sao trên OneDrive",
        "Kho: 30 ngày, 12 tháng. Tệp đơn",
    ),
];

/// What the store is made of: name, what is in it, where, and the table that is counted.
const MADE_OF: [(&str, &str, &str, &str); 6] = [
    ("dl.o_orders", "dl.o_orders_in", "dl.o_duckdb", "don"),
    ("dl.o_plates", "dl.o_plates_in", "dl.o_duckdb", "tam"),
    ("dl.o_chats", "dl.o_chats_in", "dl.o_duckdb", "chat"),
    ("dl.o_files", "dl.o_files_in", "dl.o_folder", "tep"),
    ("dl.o_cases", "dl.o_cases_in", "dl.o_duckdb", "truong_hop"),
    ("dl.o_vectors", "dl.o_vectors_in", "dl.o_duckdb", "vector"),
];

#[component]
pub(crate) fn Overview(part: Part) -> Element {
    let links = try_use_context::<KnowLink>();
    let ways = try_use_context::<Ways>();
    let flow = try_use_context::<Page>();
    let all = got::<Tables>(&part.talk.data.read(), &all_tables());
    let users = flow.map_or(vec![], |f| f.model.read().users("Đơn hoàn thành"));
    let go = part.go;
    rsx! {
        div { class: "kd-cuon", "data-role": "dl-tong-quan",
            h4 { class: "kd-h4 mt-1", {t("dl.way_of_order")} }
            div { class: "kd-bang",
                svg { class: "kd-sd", "viewBox": "0 0 960 176", role: "img", "aria-label": t("dl.way_label"),
                    defs {
                        marker { id: "kd-mt3", "viewBox": "0 0 8 8", "refX": "7", "refY": "4", "markerWidth": "7", "markerHeight": "7", orient: "auto",
                            path { class: "kd-dau", d: "M0 0 8 4 0 8" }
                        }
                    }
                    for d in ["M186 88H226", "M400 78C430 78 420 46 452 46", "M400 98C430 98 420 130 452 130", "M656 46C700 46 690 46 730 46", "M656 58C700 58 690 122 730 122", "M656 134H730"] {
                        path { "marker-end": "url(#kd-mt3)", d }
                    }
                    for (x, y, w, name, under) in WAY {
                        g {
                            rect { x: "{x}", y: "{y}", width: "{w}", height: "52", rx: "9" }
                            text { x: "{x + 12}", y: "{y + 22}", {name} }
                            text { class: "kd-p", x: "{x + 12}", y: "{y + 40}", {under} }
                        }
                    }
                }
            }
            h4 { class: "kd-h4", {t("dl.made_of")} }
            if all.is_none() && part.talk.settled {
                Note { words: t("kho.ask_failed"), on_retry: part.talk.again }
            }
            div { class: "kd-bang",
                table { class: "w-full border-collapse", "data-role": "dl-gom",
                    thead {
                        tr {
                            th { class: HEAD, scope: "col", {t("dl.c_part")} }
                            th { class: HEAD, scope: "col", {t("dl.c_holds")} }
                            th { class: HEAD, scope: "col", {t("dl.d_kept")} }
                            th { class: format!("{HEAD} kd-phai"), scope: "col", {t("dl.c_now")} }
                        }
                    }
                    tbody {
                        for (name, holds, place, table) in MADE_OF {
                            tr {
                                td { class: TD, b { {t(name)} } }
                                td { class: TD,
                                    {t(holds)}
                                    if table == "truong_hop" {
                                        if let Some(KnowLink(know)) = links {
                                            " "
                                            button { class: "kt-lien", r#type: "button", "data-role": "dl-truong-hop", onclick: move |_| know.call(Known::Cases), {t("dl.see_known")} }
                                        }
                                    }
                                    if table == "vector" {
                                        " "
                                        button { class: "kt-lien", r#type: "button", onclick: move |_| go.call(To::Tab(VECTORS)), {t("dl.see")} }
                                    }
                                }
                                td { class: TD,
                                    {t(place)}
                                    if table == "vector" {
                                        ", " {t("dl.table_word")} " "
                                        button { class: "kt-lien", r#type: "button", onclick: move |_| go.call(To::Table("vector".into())), "vector" }
                                    }
                                }
                                td { class: format!("{TD} kd-phai"), {all.as_ref().and_then(|a| a.rows(table)).map(thousands).unwrap_or_default()} }
                            }
                        }
                    }
                }
            }
            p { class: "mt-2 text-[var(--text-muted)]", {t("dl.one_file")} " "
                button { class: "kt-lien", r#type: "button", onclick: move |_| go.call(To::Tab(TABLES)), {t("dl.see_tables")} }
            }
            h4 { class: "kd-h4", {t("dl.used_by")} }
            if users.is_empty() {
                p { class: "text-[var(--text-muted)]", {t("dl.used_by_none")} }
            } else {
                div { class: "kd-bang",
                    table { class: "w-full border-collapse", "data-role": "dl-quy-trinh",
                        tbody {
                            for (i, (process, skill, n, step, link)) in users.into_iter().enumerate() {
                                tr { key: "{i}",
                                    td { class: TD,
                                        button {
                                            class: "kt-lien",
                                            r#type: "button",
                                            onclick: move |_| {
                                                if let (Some(f), Some(w)) = (flow, ways) {
                                                    f.go(Some(skill.clone()), Some(step.id.clone()));
                                                    w.workflow.call(());
                                                }
                                            },
                                            {process}
                                        }
                                    }
                                    td { class: TD, "{n}. {step.title}" }
                                    td { class: TD, {t(if link.dir == Dir::Read { "dl.reads" } else { "dl.writes" })} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each layer of a drawing lights its own way, and what goes to Gemini is dim while it is off.
    #[test]
    fn a_layer_lights_only_where_it_goes() {
        assert_eq!(lit("a", true, Some(0)), "kd-sang");
        assert_eq!(lit("c", true, Some(0)), "kd-mo");
        assert_eq!(lit("s", true, None), "");
        assert_eq!(lit("a", false, Some(0)), "kd-mo");
        assert_eq!(lit("h", false, Some(0)), "kd-sang");
        assert_eq!(lit("ach", false, None), "");
    }
}
