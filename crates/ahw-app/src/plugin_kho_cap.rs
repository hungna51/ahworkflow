//! G18i M3, articles 4.5 and 4.12: the page of the four levels, one entry through all of them, and
//! the buttons that lead there from every table and every row and back again.

use ahw_core::plugin_kho::{Kho, Relation};
use ahw_core::plugin_kho_du::{
    DATA, ORDERS, Orders, PLATE_PRICES, Row, Rows, Table, answer, query, text,
};
use ahw_core::plugin_kho_kiem::laws_query;
use ahw_core::plugin_kho_mt::{ARROWS, Arrows, End};
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::plugin_kho::{NOTE, Panel, SMALL, focus as focus_on, full_name};
use crate::plugin_kho_bang::use_kept_talk;
use crate::plugin_kho_bc::Desk;
use crate::plugin_kho_cho::record_of;
use crate::plugin_kho_ho_so::{Go, laws_of};
use crate::plugin_kho_muc::{
    Facts, Focus, HOLES, Place, Sec, Sheet, Spot, Stored, TABS, dot, home, level_of, level_words,
    thousands,
};
use crate::plugin_tab::Run;
use crate::strings::t;

/// Opens the page of the four levels; given by the screen to everything in it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct See(pub Callback<Focus>);

/// The level and ID of an entry; it opens the entry through the four levels.
#[component]
pub(crate) fn IdButton(
    ma: String,
    /// Only the ID, for a row of a table.
    #[props(default)]
    short: bool,
) -> Element {
    // A store from before the levels gives no IDs.
    let old = try_use_context::<Desk>().is_some_and(|d| !(d.on)());
    let Some(level) = level_of(&ma).filter(|_| !old) else {
        return rsx! {};
    };
    let whole = format!("{}: {ma}", level_words(level));
    let words = if short { ma.clone() } else { whole.clone() };
    let Some(See(see)) = try_use_context::<See>() else {
        return rsx! { span { class: "kt-ma self-start", "data-role": "kho-ma", {dot(Some(level))} {words} } };
    };
    rsx! {
        button {
            class: "kt-ma self-start",
            r#type: "button",
            "data-role": "kho-ma",
            title: t("kho.see_entry"),
            "aria-label": whole,
            onclick: move |e| {
                e.stop_propagation();
                see.call(Focus::Entry(ma.clone()));
            },
            {dot(Some(level))}
            {words}
        }
    }
}

/// The level of a table; it opens the page of the levels with this table lit up.
#[component]
pub(crate) fn LevelButton(table: String, level: u8) -> Element {
    let words = level_words(level);
    let Some(See(see)) = try_use_context::<See>() else {
        return rsx! { span { class: "kt-ma ml-auto", {dot(Some(level))} {words} } };
    };
    rsx! {
        button {
            class: "kt-ma ml-auto",
            r#type: "button",
            "data-role": "kho-cap",
            title: t("kho.see_table"),
            "aria-label": words.clone(),
            onclick: move |_| see.call(Focus::Table(table.clone())),
            {dot(Some(level))}
            {words.clone()}
        }
    }
}

/// What a person calls a table of the store.
pub(crate) fn table_name(table: &str, facts: &Facts) -> String {
    // The lists that are only seen keep the names below, which say what they are of.
    let seen = |b: &&Table| b.read_only() && b.ten != PLATE_PRICES;
    if let Some(b) = facts.table(table).filter(|b| !seen(b)) {
        return b.nhan.clone();
    }
    let words = match table {
        "vat_lieu" => "kho.materials",
        "khach" => "kho.companies",
        "bi_danh" => "kho.c_alias",
        "khach_2" => "kho.level_2_list",
        "khach_ten" => "kho.tb_firm_names",
        "khach_nguon" => "kho.tb_firm_source",
        "nhom_ct" => "kho.tb_groups",
        "nhom_ct_vien" => "kho.tb_members",
        "nhom_ct_hoi" => "kho.tb_member_asks",
        "don" => "kho.c_order",
        "tep" => "kho.order_files",
        "tam" => "kho.plates",
        "cho_duyet" => "kho.tb_waiting",
        "quan_he" => "kho.relations",
        HOLES => "kho.box_holes",
        "don_khach_1" => "kho.tb_order_branch",
        "don_khach_2" => "kho.tb_order_second",
        "don_kho" => "kho.tb_order_folder",
        "tam_cong_doan" => "kho.tb_plate_steps",
        "tam_hinh" => "kho.tb_plate_pictures",
        "chat" => "kho.tb_chat",
        "ban_ve_thay" => "kho.tb_drawings",
        "quy_chuan" => "kho.standards",
        "lich_su_tu_vung" => "kho.history",
        "lich_su_du_lieu" => "kho.table_history",
        _ => return table.to_owned(),
    };
    t(words).to_owned()
}

/// Where a person works with a table.
pub(crate) fn place_of_table(table: &str, facts: &Facts) -> Option<Place> {
    let records = |sec| Some(Place::new(sec, Spot::Main));
    let sheet = |sec, s| Some(Place::new(sec, Spot::Sheet(s)));
    match table {
        "vat_lieu" | "bi_danh" => records(Sec::Materials),
        "khach" | "khach_2" | "khach_ten" | "khach_nguon" | "nhom_ct" | "nhom_ct_vien"
        | "nhom_ct_hoi" => records(Sec::Firms),
        "quy_chuan" => sheet(Sec::Firms, Sheet::Standards),
        "quan_he" => sheet(Sec::Orders, Sheet::Links),
        HOLES => facts
            .level(HOLES)
            .and_then(|_| sheet(Sec::Orders, Sheet::Holes)),
        "tam" | "tam_cong_doan" | "tam_hinh" => sheet(Sec::Orders, Sheet::Plates),
        "don" | "tep" | "chat" | "cho_duyet" | "don_kho" | "don_khach_1" | "don_khach_2"
        | "ban_ve_thay" => records(Sec::Orders),
        "lich_su_tu_vung" | "lich_su_du_lieu" => sheet(Sec::Levels, Sheet::History),
        _ => {
            let b = facts.table(table)?;
            if let Some(sec) = home(b) {
                return sheet(sec, Sheet::Data(b.ten.clone()));
            }
            let mut all = TABS.iter().flat_map(|p| p.secs().iter().copied());
            records(all.find(|s| facts.records(*s) == Some(table))?)
        }
    }
}

/// The ID of a relation between two orders: the store makes it of what names the row.
pub(crate) fn relation_id(r: &Relation) -> String {
    let parts = [&r.ten_tam, &r.ma_goc, &r.ten_tam_goc].map(String::as_str);
    format!("D-QHD-{}-{}", r.id_don, parts.join("-"))
}

/// Where the entry with this ID is shown and changed. `None` when the store no longer has it.
pub(crate) fn place_of(ma: &str, kho: &Kho, facts: &Facts) -> Option<Go> {
    let table = facts.table_of(ma)?;
    if let Some(go) = record_of(ma, table, kho, facts) {
        return Some(go);
    }
    let place = place_of_table(table, facts)?;
    match table {
        "quan_he" => {
            let this = kho.quan_he.iter().find(|r| relation_id(r) == ma)?;
            Some((place, Some(this.id())))
        }
        "quy_chuan" => {
            let id = ma.rsplit('-').next()?.parse::<i64>().ok()?;
            let firm = (kho.cong_ty.iter())
                .find(|c| c.quy_chuan.iter().any(|q| q.id == id))
                .map(|c| c.id());
            let group = (kho.nhom_ct.iter())
                .find(|g| g.quy_chuan.iter().any(|q| q.id == id))
                .map(|g| g.row());
            Some((Place::new(Sec::Firms, Spot::Main), Some(firm.or(group)?)))
        }
        // What belongs to an order names it after its own code: `D-TAM-7-A1`.
        "tam" | "tep" | "chat" | "tam_cong_doan" | "tam_hinh" | "don_kho" | "don_khach_1"
        | "don_khach_2" | "ban_ve_thay" => {
            let order = ma.split('-').nth(2)?.parse::<i64>().ok()?;
            Some((Place::new(Sec::Orders, Spot::Main), Some(order.to_string())))
        }
        _ if facts.table(table).is_some() => Some((place, Some(ma.to_owned()))),
        _ => Some((place, None)),
    }
}

/// The query for every arrow of one entry; most ends the store sends at once.
pub(crate) fn arrows_of(ma: &str) -> Value {
    let a = json!({ "hanh_dong": "di", "tu": ma, "buoc": 1, "gioi_han": 200 });
    query(&format!("di:{ma}"), ARROWS, a)
}

/// The rows of one table that point to an entry.
#[derive(Debug, Clone, PartialEq, Default)]
struct Pointing {
    table: String,
    total: u64,
    rows: Vec<End>,
}

/// One entry, taken apart by level. The second level is the relations themselves.
#[derive(Debug, Clone, PartialEq, Default)]
struct Through {
    names: Vec<End>,
    facts: Vec<Pointing>,
    rules: Vec<End>,
}

fn through(a: &Arrows, facts: &Facts) -> Through {
    let mut all = Through::default();
    let put = |list: &mut Vec<End>, e: &End| {
        if !list.iter().any(|x| x.ma == e.ma) {
            list.push(e.clone());
        }
    };
    let mut add = |e: &End, more: u64| match level_of(&e.ma) {
        Some(1) => put(&mut all.names, e),
        Some(3) => {
            let table = facts.table_of(&e.ma).unwrap_or_default();
            let at = match all.facts.iter().position(|p| p.table == table) {
                Some(i) => i,
                None => {
                    all.facts.push(Pointing {
                        table: table.to_owned(),
                        ..Pointing::default()
                    });
                    all.facts.len() - 1
                }
            };
            let group = &mut all.facts[at];
            let had = group.rows.len();
            put(&mut group.rows, e);
            group.total += (group.rows.len() - had) as u64 + more;
        }
        Some(4) => put(&mut all.rules, e),
        _ => {}
    };
    add(&a.tu, 0);
    for b in &a.nhanh {
        // What the answer left out is of the kind of its last row.
        let left = b.tong.saturating_sub(b.muc.len() as u64);
        let last = b.muc.len().saturating_sub(1);
        for (i, m) in b.muc.iter().enumerate() {
            add(&m.toi, if i == last { left } else { 0 });
        }
    }
    all
}

/// The entry an arrow ends at, leading to where a person works with it.
pub(crate) fn entry_link(e: &End, kho: &Kho, facts: &Facts, on_go: Callback<Go>) -> Element {
    let name = e.name().to_owned();
    let words = rsx! {
        {dot(level_of(&e.ma))}
        {name}
        if !e.ma.is_empty() {
            span { class: format!("font-normal {NOTE}"), " {e.ma}" }
        }
    };
    match place_of(&e.ma, kho, facts) {
        Some(to) => rsx! {
            button { class: "kt-lien", r#type: "button", onclick: move |_| on_go.call(to.clone()), {words} }
        },
        None => rsx! { span { {words} } },
    }
}

/// How many entries are shown before the rest is folded away.
const SHORT: usize = 6;

/// The first ones, the others behind a line that says how many.
fn few(all: Vec<Element>) -> Element {
    let mut all = all.into_iter();
    let first: Vec<Element> = all.by_ref().take(SHORT).collect();
    let rest: Vec<Element> = all.collect();
    let left = t("kho.more_rows").replace("{n}", &rest.len().to_string());
    rsx! {
        div { class: "kt-hang", for (i, e) in first.into_iter().enumerate() { div { key: "{i}", {e} } } }
        if !rest.is_empty() {
            details {
                summary { class: format!("cursor-pointer {NOTE}"), {left} }
                div { class: "kt-hang", for (i, e) in rest.into_iter().enumerate() { div { key: "{i}", {e} } } }
            }
        }
    }
}

/// `2. Quan hệ` with the question it answers.
fn step(level: u8, on: bool, sample: bool, body: Element) -> Element {
    let (name, asks, code) = match level {
        1 => ("kho.level_names", "kho.asks_names", "T-VL-0014"),
        2 => ("kho.level_links", "kho.asks_links", "Q-QH-0011"),
        3 => ("kho.level_facts", "kho.asks_facts", "D-BE-0045"),
        _ => ("kho.level_rules", "kho.asks_rules", "L-GC-07"),
    };
    rsx! {
        li { class: if on { "kt-bac kt-co" } else { "kt-bac" }, "data-cap": "{level}",
            div {
                h3 { {dot(Some(level))} "{level}. " {t(name)} }
                p { {t(asks)} }
                if sample {
                    p { class: NOTE, {t("kho.code_like")} " {code}" }
                }
            }
            div { class: "flex min-w-0 flex-col gap-2", {body} }
        }
    }
}

/// One entry through the four levels.
#[component]
pub(crate) fn Steps(
    arrows: Arrows,
    /// The laws of the entry, and those of the whole store.
    laws: (Vec<Row>, Vec<Row>),
    kho: Kho,
    facts: Facts,
    on_go: Callback<Go>,
) -> Element {
    let own = level_of(&arrows.tu.ma);
    let all = through(&arrows, &facts);
    let link = |e: &End| entry_link(e, &kho, &facts, on_go);
    let none = |words: &'static str| rsx! { p { class: NOTE, {t(words)} } };
    let spelled = (kho.vat_lieu.iter())
        .find(|m| m.ma_id.as_deref() == Some(&arrows.tu.ma))
        .map(|m| m.bi_danh.join(", "))
        .filter(|s| !s.is_empty());
    let names = rsx! {
        if all.names.is_empty() {
            {none("kho.no_names")}
        } else {
            {few(all.names.iter().map(link).collect())}
        }
        if let Some(words) = spelled {
            p { {t("kho.c_alias")} ": {words}" }
        }
    };
    let links = rsx! {
        if own == Some(2) {
            {link(&arrows.tu)}
        } else if arrows.nhanh.is_empty() {
            {none("kho.no_links")}
        }
        if !arrows.nhanh.is_empty() {
            ul { class: "kt-ke",
                for (i, b) in arrows.nhanh.iter().enumerate() {
                    li { key: "{i}",
                        {b.quan_he.clone()}
                        for (j, m) in b.muc.iter().take(3).enumerate() {
                            span { key: "{j}", class: "ml-2",
                                {link(&m.toi)}
                                if let Some(why) = &m.chua_noi {
                                    span { class: "text-[var(--warn)]", " {why}" }
                                }
                                if m.suy_ra.is_some() {
                                    span { class: NOTE, " " {t("kho.inferred")} }
                                }
                            }
                        }
                        if b.tong > 3 {
                            span { class: format!("ml-2 {NOTE}"), {t("kho.and_more").replace("{n}", &thousands(b.tong - 3))} }
                        }
                    }
                }
            }
        }
        if !arrows.suy_ra.is_empty() {
            div { class: "kt-suy", "data-role": "kho-suy-ra",
                p { class: NOTE, {t("kho.worked_out")} }
                for (i, s) in arrows.suy_ra.iter().enumerate() {
                    p { key: "{i}",
                        {link(&s.toi)}
                        span { class: NOTE, " {s.kieu}: {s.qua.join(\", \")}" }
                    }
                }
            }
        }
    };
    let rows = rsx! {
        if all.facts.is_empty() {
            {none("kho.no_facts")}
        }
        for p in all.facts.iter() {
            div { key: "{p.table}",
                p { class: NOTE, {table_name(&p.table, &facts)} " ({thousands(p.total)})" }
                {few(p.rows.iter().map(link).collect())}
                if p.total > p.rows.len() as u64 {
                    p { class: NOTE, {t("kho.left_out").replace("{n}", &thousands(p.total - p.rows.len() as u64))} }
                }
            }
        }
    };
    let end = |r: &Row| End {
        ma: r.get("ma_id").map(text).unwrap_or_default(),
        ten: r.get("khi").map(text).unwrap_or_default(),
        ..End::default()
    };
    let (own_laws, whole) = laws;
    // An arrow may lead to a law the store names too.
    let mut decide = all.rules.clone();
    for e in own_laws.iter().map(end) {
        if !decide.iter().any(|x| x.ma == e.ma) {
            decide.push(e);
        }
    }
    let decide = rsx! {
        if decide.is_empty() {
            {none("kho.no_rules_own")}
        } else {
            {few(decide.iter().map(link).collect())}
        }
        if !whole.is_empty() {
            details { "data-role": "kho-luat-chung",
                summary { class: format!("cursor-pointer {NOTE}"), {t("kho.laws_whole").replace("{n}", &whole.len().to_string())} }
                div { class: "kt-hang", for (i, r) in whole.iter().enumerate() { div { key: "{i}", {link(&end(r))} } } }
            }
        }
    };
    rsx! {
        ol { class: "kt-cap",
            {step(1, own == Some(1), false, names)}
            {step(2, own == Some(2), false, links)}
            {step(3, own == Some(3), false, rows)}
            {step(4, own == Some(4), false, decide)}
        }
    }
}

/// Every table by level, with how many rows it has and how many wait for evidence.
#[component]
fn Tables(facts: Facts, lit: Option<String>, on_go: Callback<Go>) -> Element {
    let button = |b: &Stored| {
        let on = lit.as_deref() == Some(&b.table);
        let to = place_of_table(&b.table, &facts);
        rsx! {
            button {
                key: "{b.table}",
                class: if on { format!("{SMALL} kt-sang") } else { SMALL.to_owned() },
                r#type: "button",
                "data-bang": b.table.clone(),
                "aria-current": on.to_string(),
                disabled: to.is_none(),
                onclick: move |_| {
                    if let Some(to) = &to {
                        on_go.call((to.clone(), None));
                    }
                },
                {table_name(&b.table, &facts)}
                if let Some(n) = b.rows {
                    span { class: "ml-1 font-normal", {thousands(n)} }
                }
                if b.missing > 0 {
                    span { class: "ml-1 font-normal", " · {thousands(b.missing)} " {t("kho.n_missing")} }
                }
            }
        }
    };
    let words = [
        "kho.join_names",
        "kho.join_links",
        "kho.join_facts",
        "kho.join_rules",
    ];
    rsx! {
        ol { class: "kt-cap",
            for (level, words) in (1u8..).zip(words) {
                {step(level, false, true, rsx! {
                    div { class: "flex flex-wrap gap-1.5",
                        for b in facts.levels.iter().filter(|b| b.level == level) {
                            {button(b)}
                        }
                    }
                    p { class: NOTE, {t(words)} }
                })}
            }
        }
    }
}

/// The entries the page offers to look at, one of each kind.
fn samples(kho: &Kho, data: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    let busiest = kho.vat_lieu.iter().max_by_key(|m| m.so_tam);
    let mut all: Vec<(String, String)> = vec![];
    all.extend(busiest.and_then(|m| Some((m.ma_id.clone()?, m.ten.clone()))));
    for table in ["khuon", "cong_doan"] {
        let row =
            answer::<Rows>(data, &format!("mau:{table}")).and_then(|r| r.dong.into_iter().next());
        let of = |k: &str| row.as_ref().and_then(|r| r.get(k)).map(text);
        all.extend(of("ma_id").zip(of("ten")));
    }
    let firm = kho.cong_ty.iter().max_by_key(|c| c.so_don);
    all.extend(firm.and_then(|c| Some((c.ma_id.clone()?, full_name(c)))));
    let order = answer::<Orders>(data, "mau:don").and_then(|o| o.don.into_iter().next());
    all.extend(order.and_then(|o| Some((o.ma_id.clone()?, o.ma))));
    all.retain(|s| !s.0.is_empty());
    all
}

/// The page of the four levels.
#[component]
pub(crate) fn Four(
    focus: Focus,
    kho: Option<Kho>,
    facts: Facts,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    /// To the row or table the page was opened from.
    on_back: Option<Callback<()>>,
    on_go: Callback<Go>,
) -> Element {
    let see = try_use_context::<See>();
    let mut plate = use_signal(|| false);
    let whole = focus == Focus::All || matches!(focus, Focus::Table(_));
    let mut wanted = vec![];
    if whole {
        let one = json!({ "hanh_dong": "ds", "gioi_han": 1, "tu": 0 });
        wanted.push(query("mau:don", ORDERS, one));
        for table in ["khuon", "cong_doan"] {
            if facts.table(table).is_some() {
                let a = json!({ "hanh_dong": "xem", "bang": table, "gioi_han": 1, "tu": 0 });
                wanted.push(query(&format!("mau:{table}"), DATA, a));
            }
        }
    }
    // The plate to follow is the first one of the newest order: each step is known from the last.
    let mut known = use_signal(Vec::<String>::new);
    let entry = match &focus {
        Focus::Entry(ma) => Some(ma.clone()),
        _ => None,
    };
    wanted.extend(entry.iter().flat_map(|ma| [arrows_of(ma), laws_query(ma)]));
    if plate() {
        wanted.extend((known.read().iter()).flat_map(|ma| [arrows_of(ma), laws_query(ma)]));
    }
    let talk = use_kept_talk(
        wanted,
        kho.as_ref(),
        rev,
        disabled,
        run,
        use_callback(|()| {}),
    );
    let data = talk.data.read();
    let order = answer::<Orders>(&data, "mau:don")
        .and_then(|o| o.don.into_iter().next())
        .and_then(|o| o.ma_id);
    let first = order.as_ref().and_then(|ma| {
        let a = answer::<Arrows>(&data, &format!("di:{ma}"))?;
        let mut ends = a.nhanh.into_iter().flat_map(|b| b.muc).map(|m| m.toi.ma);
        ends.find(|ma| facts.table_of(ma) == Some("tam"))
    });
    let next: Vec<String> = order.into_iter().chain(first.clone()).collect();
    use_effect(use_reactive!(|next| {
        if *known.peek() != next {
            known.set(next);
        }
    }));
    let laws = |a: &Arrows| laws_of(&data, std::slice::from_ref(&a.tu.ma));
    let arrows = |ma: &String| answer::<Arrows>(&data, &format!("di:{ma}"));
    let waiting = || {
        rsx! {
            p { class: NOTE, role: "status",
                {if talk.settled { (talk.refused)().unwrap_or_else(|| t("kho.ask_failed").to_owned()) } else { t("plugintab.loading").to_owned() }}
            }
        }
    };
    let shown = entry.as_ref().and_then(arrows);
    let title = match (&entry, &shown) {
        (Some(ma), a) => {
            let name = a.as_ref().map(|a| a.tu.name()).filter(|s| !s.is_empty());
            t("kho.entry_levels").replace("{x}", name.unwrap_or(ma))
        }
        _ => t("kho.four_title").to_owned(),
    };
    let offered = kho.as_ref().map(|k| samples(k, &data)).unwrap_or_default();
    let follow = first.as_ref().and_then(arrows);
    let lit = match &focus {
        Focus::Table(b) => Some(b.clone()),
        _ => None,
    };
    rsx! {
        article { class: "kt-bon", "aria-label": t("kho.part_levels"), "data-role": "kho-bon-cap",
            header { class: "flex flex-wrap items-center gap-2",
                h2 { id: "kho-cap-ten", class: "mr-2 text-lg font-semibold [overflow-wrap:anywhere]", tabindex: "-1", {title} }
                if let Some(back) = on_back {
                    button { class: SMALL, r#type: "button", "data-role": "kho-ve-noi-lam", onclick: move |_| back.call(()), {t("kho.back_to_work")} }
                }
                if !whole {
                    button { class: SMALL, r#type: "button", onclick: move |_| {
                        if let Some(s) = see {
                            s.0.call(Focus::All);
                        }
                    }, {t("kho.see_all")} }
                } else {
                    button { class: SMALL, r#type: "button", "data-role": "kho-tam-mau", "aria-expanded": plate().to_string(), onclick: move |_| {
                        plate.toggle();
                        if plate() {
                            focus_on("#kho-ben-ten");
                        }
                    }, {t("kho.follow_plate")} }
                }
            }
            if whole {
                if !offered.is_empty() {
                    p { class: "flex flex-wrap gap-x-4 gap-y-1",
                        span { class: NOTE, {t("kho.try_one")} }
                        for (ma, name) in offered {
                            button { key: "{ma}", class: "kt-lien", r#type: "button", onclick: move |_| {
                                if let Some(s) = see {
                                    s.0.call(Focus::Entry(ma.clone()));
                                }
                            }, {name} }
                        }
                    }
                }
                Tables { facts: facts.clone(), lit, on_go }
            } else if let (Some(a), Some(k)) = (shown, kho.clone()) {
                if !a.nhac.is_empty() {
                    p { class: "text-[var(--warn)]", {a.nhac.clone()} }
                }
                Steps { laws: laws(&a), arrows: a, kho: k, facts: facts.clone(), on_go }
            } else {
                {waiting()}
            }
        }
        if plate() && whole {
            Panel {
                title: match &follow { Some(a) => t("kho.plate_levels").replace("{x}", a.tu.name()), None => t("kho.follow_plate").to_owned() },
                close: move |()| plate.set(false),
                foot: rsx! {},
                if let (Some(a), Some(k)) = (follow, kho.clone()) {
                    Steps { laws: laws(&a), arrows: a, kho: k, facts, on_go }
                } else {
                    {waiting()}
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_muc::Part;
    use crate::plugin_kho_muc::tests::data;
    use serde_json::Map;

    /// The answers of a store that names the start of its IDs, as the real one does.
    pub(crate) fn coded() -> Map<String, Value> {
        let mut all = data();
        let level = |cap: u8, tables: &[(&str, &str, u64)]| {
            let bang: Vec<Value> = (tables.iter())
                .map(|(ma, ten, n)| json!({ "ma": ma, "ten": ten, "so_dong": n }))
                .collect();
            json!({ "cap": cap, "bang": bang })
        };
        let cap = [
            level(
                1,
                &[
                    ("T-VL", "vat_lieu", 1005),
                    ("T-KH", "khach", 3),
                    ("T-KH2", "khach_2", 1),
                    ("T-NCT", "nhom_ct", 1),
                    ("T-TN", "thuat_ngu", 1002),
                    ("T-BM", "be_mat", 7),
                    ("T-CD", "cong_doan", 3),
                    ("T-TP", "ten_phu", 7),
                ],
            ),
            level(
                2,
                &[
                    ("Q-LO", "dn_loai", 7),
                    ("Q-QH", "dn_quan_he", 7),
                    ("Q-PR", "dn_property", 7),
                ],
            ),
            level(
                3,
                &[
                    ("D-DON", "don", 12),
                    ("D-TEP", "tep", 40),
                    ("D-TAM", "tam", 90),
                    ("D-QHD", "quan_he", 1),
                    ("D-TC", "chat", 80),
                    ("D-TCD", "tam_cong_doan", 5),
                    ("D-KN", "khuon", 4),
                    ("D-BE", "be_90", 7),
                    ("D-DF", "be_day", 7),
                    ("D-BND", "be_nhon", 7),
                    ("D-BNR", "be_nhon_r", 7),
                    ("D-BT", "be_thu", 7),
                    ("D-GH", "gioi_han", 7),
                    ("D-TH", "truong_hop", 7),
                    ("D-LOI", "loi_don", 7),
                    ("D-KT", "kho_vat_lieu", 7),
                    ("D-GVL", "gia_vat_lieu", 7),
                    ("D-GCD", "gia_cai_dat", 7),
                ],
            ),
            level(
                4,
                &[
                    ("L-LST", "lich_su_tu_vung", 12),
                    ("L-QC", "quy_chuan", 2),
                    ("L", "luat", 7),
                ],
            ),
        ];
        all.insert("bon-cap".into(), json!({ "cap": cap }));
        let lacking = json!([{ "ten": "khuon", "thieu": 2, "co": 2, "tong": 4 }]);
        all.insert(
            "dem".into(),
            json!({ "ai_can_bang_chung": true, "bang": lacking }),
        );
        all
    }

    pub(crate) fn firms() -> Kho {
        serde_json::from_value(json!({
            "ban": 12,
            "vat_lieu": [
                { "ma_id": "T-VL-0001", "ten": "SUS304 2B", "mac": "SUS304", "ho": "Inox", "loai": "SUS", "so_tam": 9, "bi_danh": ["SUS304-2B"] },
                { "ma_id": "T-VL-0002", "ten": "SPHC", "mac": "SPHC", "ho": "Thép", "loai": "SS", "so_tam": 3 }],
            "nhom_ct": [{ "id": 3, "ma_id": "T-NCT-0003", "ten": "Hãng N", "thanh_vien": [], "so_don": 0,
                "quy_chuan": [{ "id": 2, "nhom": "uon", "noi_dung": "Không khoan mồi", "can_cu": "đơn 900112" }] }],
            "cong_ty": [
                { "ma_id": "T-KH-0001", "cac_ma": ["T-KH-0001"], "ten": "Khách A", "so_don": 3,
                  "quy_chuan": [{ "id": 1, "nhom": "uon", "noi_dung": "V lớn hơn", "can_cu": "đơn 900112" }] },
                { "ma_id": "T-KH2-0001", "cac_ma": ["T-KH2-0001"], "ten": "Cuối", "cap_1": "Khách A", "so_don": 1 }],
            "quan_he": [{ "id_don": 7, "ma": "900208", "ma_goc": "900112", "loai": "lap_lai", "trang_thai": "may_doc", "tinh_trang_goc": "co" }]
        }))
        .unwrap()
    }

    /// KN 32: from every table to the page of the levels, and from there back to that very table.
    #[test]
    fn kn_32_every_table_leads_to_the_levels_and_back() {
        let facts = Facts::read(&coded());
        let mut seen = 0;
        for sec in TABS.iter().flat_map(|p| p.secs()).copied() {
            let spots = crate::plugin_kho_muc::sheets(sec, &facts);
            let mut all: Vec<Place> = (spots.into_iter())
                .filter(|s| *s != Sheet::Missing)
                .map(|s| Place::new(sec, Spot::Sheet(s)))
                .collect();
            if sec.has_records() && sec != Sec::Waiting {
                all.push(Place::new(sec, Spot::Main));
            }
            for place in all {
                let table = place.table(&facts).unwrap_or_else(|| panic!("{place:?}"));
                assert_eq!(place_of_table(&table, &facts), Some(place), "{table}");
                assert!(facts.level(&table).is_some(), "{table}");
                seen += 1;
            }
        }
        // 20 data tables, the materials, firms and orders, and the five lists beside them.
        assert_eq!(seen, facts.tables.len() + 3 + 4);
        // Every table the store counts has a name a person knows and a place to work at.
        for b in &facts.levels {
            assert!(place_of_table(&b.table, &facts).is_some(), "{b:?}");
            assert_ne!(table_name(&b.table, &facts), b.table);
        }
        assert_eq!(
            Place::first(Part::Levels),
            Place::new(Sec::Levels, Spot::Four(Focus::All))
        );
    }

    /// KN 32: from an entry of every kind to its row and no other.
    #[test]
    fn kn_32_every_kind_of_entry_leads_to_its_own_row() {
        let (kho, facts) = (firms(), Facts::read(&coded()));
        let main = |sec: Sec, id: &str| Some((Place::new(sec, Spot::Main), Some(id.to_owned())));
        let data = |sec: Sec, b: &str, ma: &str| {
            let place = Place::new(sec, Spot::Sheet(Sheet::Data(b.into())));
            Some((place, Some(ma.to_owned())))
        };
        let firm = kho.cong_ty[1].id();
        let link = kho.quan_he[0].id();
        for (ma, want) in [
            ("T-VL-0001", main(Sec::Materials, "SUS304 2B")),
            ("T-KH-0001", main(Sec::Firms, "Khách A")),
            ("T-KH2-0001", main(Sec::Firms, &firm)),
            ("T-NCT-0003", main(Sec::Firms, &kho.nhom_ct[0].row())),
            ("T-CD-0002", main(Sec::Works, "2")),
            ("T-TN-0007", main(Sec::Terms, "7")),
            ("T-TP-0003", data(Sec::Terms, "ten_phu", "T-TP-0003")),
            ("T-BM-0002", data(Sec::Materials, "be_mat", "T-BM-0002")),
            ("Q-QH-0011", data(Sec::Levels, "dn_quan_he", "Q-QH-0011")),
            ("Q-LO-0002", data(Sec::Levels, "dn_loai", "Q-LO-0002")),
            ("D-DON-0007", main(Sec::Orders, "7")),
            ("D-TAM-7-A-1", main(Sec::Orders, "7")),
            ("D-TEP-7-1-Bản vẽ-a.pdf", main(Sec::Orders, "7")),
            ("D-TC-7-0", main(Sec::Orders, "7")),
            ("D-TCD-7-A-1-Bẻ", main(Sec::Orders, "7")),
            ("D-KN-0002", main(Sec::Dies, "2")),
            ("D-BE-0045", data(Sec::Bends, "be_90", "D-BE-0045")),
            ("D-LOI-0001", data(Sec::Cases, "loi_don", "D-LOI-0001")),
            (
                "D-QHD-7--900112-",
                Some((
                    Place::new(Sec::Orders, Spot::Sheet(Sheet::Links)),
                    Some(link),
                )),
            ),
            ("L-QC-0001", main(Sec::Firms, "Khách A")),
            ("L-QC-0002", main(Sec::Firms, &kho.nhom_ct[0].row())),
            ("L-GC-07", data(Sec::Levels, "luat", "L-GC-07")),
            // What the store no longer has leads nowhere.
            ("T-VL-0099", None),
            ("X-1", None),
        ] {
            let got = place_of(ma, &kho, &facts);
            if ma == "T-VL-0099" {
                // Its table is still there.
                assert_eq!(got.map(|g| g.1), Some(None), "{ma}");
                continue;
            }
            assert_eq!(got, want, "{ma}");
        }
    }

    fn arrows() -> Arrows {
        let end = |ma: &str, ten: &str| json!({ "ma": ma, "ten": ten });
        serde_json::from_value(json!({
            "tu": { "ma": "T-VL-0001", "ten": "SUS304 2B", "bang": "vat_lieu", "bang_chung": null },
            "nhanh": [
                { "quan_he": "thuộc mác", "ma": "Q-QH-0001", "chieu": "xuôi", "tong": 1, "muc": [{ "toi": end("T-TP-0004", "SUS304") }] },
                { "quan_he": "có bề mặt", "ma": "Q-QH-0003", "chieu": "xuôi", "tong": 1, "muc": [{ "toi": { "ma": null, "chu": "Lạ" }, "chua_noi": "Kho không có tên này ở Bề mặt" }] },
                { "quan_he": "dùng ở tấm", "ma": "Q-QH-0011", "chieu": "ngược", "tong": 90, "muc": (0..8).map(|i| json!({ "toi": end(&format!("D-TAM-7-A{i}"), &format!("A{i}")) })).collect::<Vec<_>>() },
                { "quan_he": "theo", "ma": "Q-QH-0038", "chieu": "ngược", "tong": 1, "muc": [{ "toi": end("L-QC-0001", "V lớn hơn") }] }],
            "suy_ra": [{ "kieu": "Bắc cầu", "toi": end("T-TP-0003", "Inox"), "qua": ["Vật liệu thuộc mác Mác", "Mác thuộc nhóm Nhóm vật liệu"] }]
        }))
        .unwrap()
    }

    #[test]
    fn an_entry_is_taken_apart_by_level_and_nothing_is_lost() {
        let all = through(&arrows(), &Facts::read(&coded()));
        let ids = |l: &[End]| l.iter().map(|e| e.ma.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&all.names), ["T-VL-0001", "T-TP-0004"]);
        assert_eq!(ids(&all.rules), ["L-QC-0001"]);
        let [plates] = all.facts.as_slice() else {
            panic!("{:?}", all.facts);
        };
        assert_eq!((plates.table.as_str(), plates.rows.len()), ("tam", 8));
        assert_eq!(plates.total, 90);
    }

    fn drawn(root: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(root);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    #[test]
    fn an_entry_is_shown_in_four_levels_with_links_to_its_places() {
        fn draw() -> Element {
            let on_go = use_callback(|_: Go| {});
            let rule = |ma: &str, khi: &str| {
                let r = json!({ "ma": ma, "ma_id": format!("L-{ma}"), "khi": khi });
                r.as_object().unwrap().clone()
            };
            // An arrow leads to the standard already: it stands there once.
            let laws = (
                vec![rule("VL-01", "Cách viết lạ"), rule("QC-0001", "V lớn hơn")],
                vec![rule("AI-01", "Kho không có")],
            );
            rsx! { Steps { arrows: arrows(), laws, kho: firms(), facts: Facts::read(&coded()), on_go } }
        }
        let h = drawn(draw);
        for words in [
            "SUS304-2B",
            "thuộc mác",
            "Kho không có tên này ở Bề mặt",
            "Bắc cầu: Vật liệu thuộc mác Mác, Mác thuộc nhóm Nhóm vật liệu",
            "Tra tấm (90)",
            "Xem thêm 2 dòng",
            "Còn 82 dòng chưa hiện ở đây.",
            "và 87 mục nữa",
            "Cách viết lạ",
            "L-VL-01",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains("Khoan mồi"), "{h}");
        // Once as the arrow, once as a law.
        assert_eq!(h.matches("> L-QC-0001<").count(), 2, "{h}");
        let fold = h.find("Luật của cả kho (1)").unwrap();
        assert!(h.find("L-VL-01").unwrap() < fold && fold < h.find("L-AI-01").unwrap());
        assert_eq!(h.matches("kt-bac kt-co").count(), 1, "{h}");
        assert_eq!(h.matches("data-cap=").count(), 4);
        // Its own level is the first.
        assert!(h.contains("class=\"kt-bac kt-co\" data-cap=\"1\""), "{h}");
        // The word without an entry leads nowhere.
        assert!(h.contains("<span>Lạ</span>"), "{h}");
    }

    #[test]
    fn the_page_counts_every_table_and_lights_the_one_it_came_from() {
        fn draw() -> Element {
            let on_go = use_callback(|_: Go| {});
            rsx! { Tables { facts: Facts::read(&coded()), lit: "khuon", on_go } }
        }
        let h = drawn(draw);
        let facts = Facts::read(&coded());
        assert_eq!(h.matches("data-bang=").count(), facts.levels.len());
        assert_eq!(h.matches("aria-current=\"true\"").count(), 1, "{h}");
        assert!(h.contains("1.005"), "{h}");
        assert!(h.contains("2 thiếu bằng chứng"), "{h}");
        assert!(!h.contains(" 0 thiếu"), "{h}");
    }

    #[test]
    fn the_button_of_an_id_is_plain_words_where_nothing_can_open() {
        fn plain() -> Element {
            rsx! { IdButton { ma: "T-VL-0001" } IdButton { ma: "" } }
        }
        fn live() -> Element {
            let see = use_callback(|_: Focus| {});
            use_context_provider(|| See(see));
            rsx! { IdButton { ma: "D-TAM-7-A1", short: true } LevelButton { table: "khuon", level: 3 } }
        }
        let h = drawn(plain);
        assert!(
            h.contains("Cấp 1, Tên gọi: T-VL-0001") && !h.contains("<button"),
            "{h}"
        );
        assert_eq!(h.matches("kho-ma").count(), 1);
        let h = drawn(live);
        assert!(
            h.contains("aria-label=\"Cấp 3, Dữ kiện: D-TAM-7-A1\""),
            "{h}"
        );
        assert_eq!(h.matches("<button").count(), 2, "{h}");
    }
}
