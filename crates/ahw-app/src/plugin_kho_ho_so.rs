//! G18i M1: the list of one section and the record of the chosen entry: all the store knows about
//! it on one page. Adding and changing use the panels of the tables, in the place of the record.

use ahw_core::format::Display;
use ahw_core::plugin_kho::{Change, Company, Kho, Material};
use ahw_core::plugin_kho_du::{
    Bends, Column, DATA, Detail, Log, ORDERS, Opens, Orders, PAGE, PRICE_KINDS, Proof, ProofLine,
    Related, Row, Rows, Table, answer, query, summary, text,
};
use ahw_core::plugin_kho_kiem::{Laws, laws_query};
use dioxus::prelude::*;
use serde_json::{Map, Value, json};

use crate::plugin_kho::{
    Act, BOX, BTN, CARD, GROUPS, KINDS, NOTE, Open, Panel, RELS, SMALL, WordPanel, focus,
    full_name, label_of, level, other_names, sentence,
};
use crate::plugin_kho_bang::{
    LogPanel, RowPanel, Side, Talk, columns_of, facts_of, key_of, row_title, toast, use_kept_talk,
    use_settled_text, waiting_why, when,
};
use crate::plugin_kho_bc::{Desk, Evidence, use_open};
use crate::plugin_kho_cap::IdButton;
use crate::plugin_kho_don::{OrderView, fault_tag};
use crate::plugin_kho_muc::{Facts, Item, Place, Sec, Sheet, Spot, dot, items, thousands};
use crate::plugin_kho_skill::{SkillRecord, looked_up_by};
use crate::plugin_tab::Run;
use crate::strings::t;

/// Orders one page of the list holds.
const ORDERS_SHOWN: u64 = 500;

/// Where to go, and the entry to open there.
pub(crate) type Go = (Place, Option<String>);

/// What the record shows.
#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Material(Material),
    Company(Company),
    Group(i64),
    Row(Row),
    Order(Value),
}

/// The record of `id`; `None` when the store no longer has it.
fn entry(sec: Sec, id: &str, kho: &Kho, facts: &Facts) -> Option<Entry> {
    match sec {
        Sec::Materials => {
            (kho.vat_lieu.iter().find(|m| m.ten == id)).map(|m| Entry::Material(m.clone()))
        }
        Sec::Firms => match kho.group(id) {
            Some(g) => Some(Entry::Group(g.id)),
            None => kho.company(id).map(|c| Entry::Company(c.clone())),
        },
        Sec::Orders => (id.parse::<i64>().ok()).map(|n| Entry::Order(n.into())),
        _ => {
            let mut rows = facts.rows(facts.records(sec)?).iter();
            rows.find(|r| key_of(r) == id)
                .map(|r| Entry::Row(r.clone()))
        }
    }
}

impl Entry {
    fn name(&self, kho: Option<&Kho>) -> String {
        match self {
            Entry::Material(m) => m.ten.clone(),
            Entry::Company(c) => full_name(c),
            Entry::Group(id) => (kho.iter().flat_map(|k| &k.nhom_ct))
                .find(|g| g.id == *id)
                .map(|g| g.ten.clone())
                .unwrap_or_default(),
            Entry::Row(r) => r.get("ten").map(text).unwrap_or_default(),
            Entry::Order(_) => String::new(),
        }
    }

    /// The IDs the store gave it. A level 2 company of a group has one for each branch.
    fn ids(&self) -> Vec<String> {
        let one: Vec<String> = match self {
            Entry::Material(m) => m.ma_id.iter().cloned().collect(),
            Entry::Row(r) => r.get("ma_id").map(text).into_iter().collect(),
            Entry::Group(id) => vec![format!("T-NCT-{id:04}")],
            Entry::Company(c) if c.cac_ma.is_empty() => c.ma_id.iter().cloned().collect(),
            Entry::Company(c) => c.cac_ma.clone(),
            Entry::Order(id) => (id.as_i64().iter())
                .map(|n| format!("D-DON-{n:04}"))
                .collect(),
        };
        one.into_iter().filter(|s| !s.is_empty()).collect()
    }
}

/// What the page of this entry asks the store.
fn record_queries(sec: Sec, this: &Entry, facts: &Facts) -> Vec<Value> {
    let mut all = vec![];
    if facts.four_levels() {
        for ma in this.ids() {
            let a = json!({ "hanh_dong": "xem", "ma": ma });
            all.push(query(&format!("bc:{ma}"), "bang-chung", a));
            all.push(laws_query(&ma));
        }
    }
    let name = |r: &Row| r.get("ten").map(text).unwrap_or_default();
    let mut ask = |key: String, tool: &str, args: Value| all.push(query(&key, tool, args));
    match this {
        // An older plugin has no bend numbers to ask for.
        Entry::Material(m) if facts.table("be_90").is_some() => {
            let a = json!({ "hanh_dong": "be", "vat_lieu": m.ten });
            ask(format!("be:{}", m.ten), DATA, a);
        }
        Entry::Row(r) if sec == Sec::Dies => {
            let a = json!({ "hanh_dong": "be", "khuon": name(r) });
            ask(format!("be:{}", name(r)), DATA, a);
        }
        Entry::Row(r) if sec == Sec::Works => {
            let ten = name(r);
            let a = json!({ "hanh_dong": "cong-doan", "ten": ten });
            ask(format!("cd:{ten}"), DATA, a);
            let a = json!({ "hanh_dong": "xem", "bang": "thuat_ngu", "loc": { "nhom": ten }, "gioi_han": PAGE });
            ask(format!("tn:{ten}"), DATA, a);
        }
        // They are about prices as a whole, so the store gives them for no single kind.
        Entry::Row(_) if sec == Sec::Prices && facts.table("luat").is_some() => {
            let a = json!({ "hanh_dong": "xem", "bang": "luat", "loc": { "mang": "GIA" }, "gioi_han": PAGE });
            ask("lg".into(), DATA, a);
        }
        Entry::Company(c) if !facts.tables.is_empty() => {
            let a = json!({ "hanh_dong": "ds", "tim": c.ten, "gioi_han": ORDERS_SHOWN, "tu": 0 });
            ask(format!("dk:{}", c.ten), ORDERS, a);
        }
        Entry::Order(id) => {
            let a = json!({ "hanh_dong": "xem", "id": id });
            ask(format!("don:{}", text(id)), ORDERS, a);
        }
        _ => {}
    }
    all
}

/// The entry to show: the picked one, by its id or as `=name`; else the one called like the search,
/// else the first.
fn chosen(all: &[Item], pick: Option<&str>, find: &str) -> Option<String> {
    let named = |i: &&Item, p: &str| i.id == p || p.strip_prefix('=') == Some(&i.name);
    (pick.and_then(|p| all.iter().find(|i| named(i, p))))
        .or_else(|| all.iter().find(|i| i.name == find))
        .or(all.first())
        .map(|i| i.id.clone())
}

/// The list of a section, and the record of the chosen entry.
#[component]
pub(crate) fn Records(
    place: Place,
    kho: Option<Kho>,
    facts: Facts,
    /// Goes up when another part of the screen changed the store.
    stamp: u32,
    rev: u32,
    disabled: bool,
    display: Display,
    run: EventHandler<Run>,
    /// The chosen entry; without one the first of the list.
    pick: Signal<Option<String>>,
    /// On a narrow screen the record covers the list.
    cover: Signal<bool>,
    /// A panel of the lists stands where the record does.
    beside: bool,
    /// Where the list comes from, and how many questions wait in its table.
    #[props(default)]
    source: Option<String>,
    #[props(default)] asks: usize,
    /// Why the store refused the last word, and what sends the next one.
    refused: Option<String>,
    act: Callback<Act>,
    /// Back from a word to the list, on a narrow screen.
    on_word: Callback<()>,
    on_go: Callback<Go>,
    on_open: Callback<Open>,
    on_table: Callback<()>,
    on_made: Callback<()>,
    /// What the section holds, above the list.
    children: Element,
) -> Element {
    let sec = place.sec;
    let (mut pick, mut cover) = (pick, cover);
    let mut find = use_signal(String::new);
    // The text the orders are searched with, a moment after the last key.
    let mut asked = use_signal(String::new);
    use_settled_text(
        find,
        use_callback(move |s: String| {
            if *asked.peek() != s {
                asked.set(s);
            }
        }),
    );
    let mut side: Signal<Option<Side>> = use_signal(|| None);
    let mut thick: Signal<Option<String>> = use_signal(|| None);
    let said: Signal<Option<String>> = use_signal(|| None);

    let orders_key = format!("ds:{}", asked.read().trim());
    let mut wanted = vec![];
    if sec == Sec::Orders {
        let mut a = json!({ "hanh_dong": "ds", "gioi_han": ORDERS_SHOWN, "tu": 0 });
        if !asked.read().trim().is_empty() {
            a["tim"] = asked.read().trim().into();
        }
        wanted.push(query(&orders_key, ORDERS, a));
    }
    // The answers belong to the talk below: the list of the orders is read from its last ones.
    let mut listed: Signal<Option<Orders>> = use_signal(|| None);
    let all: Vec<Item> = match (sec, &kho) {
        (Sec::Orders, _) => (listed.read().iter().flat_map(|l| &l.don))
            .map(|o| Item {
                id: text(&o.id),
                name: o.ma.clone(),
                note: o.khach.clone(),
                had_faults: o.had_faults(),
                ..Item::default()
            })
            .collect(),
        (_, Some(k)) => items(sec, k, &facts, &find.read()),
        _ => vec![],
    };
    let all: Vec<Item> = all.into_iter().filter(|i| i.is_in(&place.spot)).collect();
    let picked = match pick() {
        // An order may stand further down than the page of the list.
        Some(p) if sec == Sec::Orders => Some(p),
        p => chosen(&all, p.as_deref(), &find.read()),
    };
    let this = (kho.as_ref().zip(picked.as_ref())).and_then(|(k, id)| entry(sec, id, k, &facts));
    if let Some(e) = &this {
        wanted.extend(record_queries(sec, e, &facts));
    }
    if let (Some(Side::Log(Some(id))), Some(table)) = (&*side.read(), facts.records(sec)) {
        let a = json!({ "hanh_dong": "lich-su", "bang": table, "id": id, "gioi_han": PAGE });
        wanted.push(query(&format!("ls:{}", text(id)), DATA, a));
    }
    // Materials, companies and groups have no table of their own: their history goes by ID.
    let ids = match (&*side.read(), facts.records(sec), &this) {
        (Some(Side::Log(_)), None, Some(e)) if kho.as_ref().is_some_and(Kho::by_id) => e.ids(),
        _ => vec![],
    };
    for ma in &ids {
        let a = json!({ "hanh_dong": "lich-su", "ma": ma, "gioi_han": PAGE });
        wanted.push(query(&format!("ls:{ma}"), DATA, a));
    }
    let made = use_callback(move |()| {
        side.set(None);
        on_made.call(());
    });
    let talk = use_kept_talk(wanted, kho.as_ref(), rev, disabled, run, made);
    use_effect(use_reactive!(|stamp| {
        if stamp > 0 {
            talk.again.call(());
        }
    }));
    let found = answer::<Orders>(&talk.data.read(), &orders_key).filter(|_| sec == Sec::Orders);
    use_effect(use_reactive!(|found| {
        if found.is_some() && *listed.peek() != found {
            listed.set(found);
        }
    }));
    let there = match &this {
        Some(Entry::Order(id)) => (talk.data.read()).contains_key(&format!("don:{}", text(id))),
        None => sec == Sec::Skills && picked.is_some(),
        _ => true,
    };
    use_aim(there);
    let choose = use_callback(move |id: String| {
        pick.set(Some(id));
        side.set(None);
        thick.set(None);
        cover.set(true);
        // Hidden on a wide screen: the row keeps the focus there.
        focus("#kho-ve-ds");
    });
    // The original of an order is looked for by its code: only the store knows its id.
    let to_origin = use_callback(move |code: String| {
        find.set(code.clone());
        asked.set(code);
        listed.set(None);
        pick.set(None);
    });
    // The typed words would hide an entry of this same list that a link leads to.
    let on_go = use_callback(move |to: Go| {
        find.set(String::new());
        thick.set(None);
        on_go.call(to);
    });
    let shut = use_callback(move |()| {
        side.set(None);
        focus("#kho-ho-so-ten");
    });
    let empty = all.is_empty();
    let loading = kho.is_none()
        || (sec == Sec::Orders && listed.read().is_none() && !talk.settled)
        || (sec.table().is_some() && facts.tables.is_empty() && !talk.settled)
        || (sec == Sec::Skills && facts.skills.is_none());
    let no_skills = sec == Sec::Skills && (facts.skills.as_ref()).is_some_and(|s| s.all.is_empty());
    let hidden = (listed.read().as_ref())
        .filter(|l| sec == Sec::Orders && l.tong > l.don.len() as u64)
        .map(|l| (l.don.len() as u64, l.tong));
    let name = sec.title().to_lowercase();
    let add = match sec {
        Sec::Materials => Some(t("kho.material_add")),
        Sec::Firms => Some(t("kho.company_add")),
        Sec::Orders | Sec::Waiting => None,
        _ => facts
            .table(facts.records(sec).unwrap_or_default())
            .map(|_| t("kho.add")),
    };
    let has_table = facts.records(sec).is_some() || sec == Sec::Skills;
    let panel = side.read().is_some();
    rsx! {
        section { class: "kt-ds", "aria-label": sec.title(),
            input {
                class: BOX,
                r#type: "search",
                "data-role": "kho-tim",
                "aria-label": format!("{} {name}", t("kho.find_in")),
                placeholder: format!("{} {name}", t("kho.find_in")),
                value: find(),
                oninput: move |e| {
                    find.set(e.value());
                    if sec == Sec::Orders {
                        pick.set(None);
                    }
                },
            }
            div { class: "flex flex-wrap gap-1.5",
                button { class: SMALL, r#type: "button", "data-role": "kho-dang-bang", onclick: move |_| on_table.call(()), {t("kho.as_table")} }
                if let Some(words) = add {
                    button { class: SMALL, r#type: "button", "data-role": "kho-them", disabled: kho.is_none(), onclick: move |_| {
                        if has_table {
                            side.set(Some(Side::Row(None)));
                            focus("#kho-ben [data-o]");
                        } else {
                            on_open.call(Open::New);
                        }
                    }, {words} }
                }
                if asks > 0 {
                    button { class: format!("{SMALL} text-[var(--warn)]"), r#type: "button", "data-role": "kho-con-hoi", onclick: move |_| on_table.call(()), {t("kho.asks")} " ({asks})" }
                }
            }
            if let Some(words) = source {
                p { class: NOTE, {words} }
            }
            if sec == Sec::Prices {
                p { class: "text-xs font-semibold text-[var(--warn)]", {t("kho.not_read")} }
            }
            if no_skills && !empty {
                p { class: "text-xs font-semibold text-[var(--warn)]", {t("kho.sk_none")} }
            }
            {children}
            div { id: "kho-khung", class: "min-h-0 flex-1 overflow-auto", tabindex: "-1", "aria-label": t("kho.list"), "aria-busy": loading.to_string(),
                if loading {
                    p { class: "px-2 py-10 text-center text-[var(--text-muted)]", role: "status", {t("plugintab.loading")} }
                } else if empty && (talk.lost)() {
                    p { class: "px-2 py-10 text-center text-[var(--text-muted)]", {t("kho.ask_failed")} }
                    button { class: format!("mx-auto block {BTN}"), r#type: "button", onclick: move |_| talk.again.call(()), {t("plugintab.retry")} }
                } else if empty {
                    p { class: "px-2 py-10 text-center text-[var(--text-muted)]", "data-role": "kho-trong",
                        {t(if !find.read().is_empty() { "kho.list_no_match" } else if no_skills { "kho.sk_none" } else if sec == Sec::Waiting { "kho.words_done" } else { "kho.list_none" })}
                        // The two lists that orders and people fill say how.
                        match sec {
                            Sec::Materials if find.read().is_empty() => rsx! { br {} {t("kho.materials_none_why")} },
                            Sec::Firms if find.read().is_empty() => rsx! { br {} {t("kho.companies_none_why")} },
                            _ => rsx! {},
                        }
                    }
                }
                for i in all {
                    button {
                        key: "{i.id}",
                        class: if i.inner { "kt-dong kt-thut" } else { "kt-dong" },
                        r#type: "button",
                        "data-k": i.id.clone(),
                        "aria-current": (picked.as_ref() == Some(&i.id)).to_string(),
                        onclick: {
                            let id = i.id.clone();
                            move |_| choose.call(id.clone())
                        },
                        span { {i.name.clone()} {fault_tag(i.had_faults)} }
                        if !i.note.is_empty() {
                            span { class: "kt-so", {i.note.clone()} }
                        }
                    }
                }
                if let Some((n, of)) = hidden {
                    p { class: format!("p-2 {NOTE}"), role: "status", "{thousands(n)} / {thousands(of)}. " {t("kho.type_for_more")} }
                }
            }
        }
        // A panel of the lists is drawn by the screen itself.
        if panel && !beside {
            Beside { sec, ids, name: this.as_ref().map(|e| e.name(kho.as_ref())), kho, facts, side, talk, disabled, display, close: shut }
        } else if sec == Sec::Waiting {
            if let (Some(k), Some(word)) = (kho.clone(), kho.as_ref().and_then(|k| k.tu_la.iter().find(|w| Some(&w.cach_viet) == picked.as_ref())).cloned()) {
                // Another word is another panel: its boxes start empty.
                WordPanel { key: "{word.cach_viet}", word, kho: k, refused, disabled, act, close: on_word }
            }
        } else if !beside {
            article {
                class: if cover() { "kt-hs kt-mo" } else { "kt-hs" },
                "aria-label": t("kho.record"),
                "data-role": "kho-ho-so",
                button { id: "kho-ve-ds", class: format!("kt-ve {SMALL}"), r#type: "button", onclick: move |_| {
                    cover.set(false);
                    focus("#kho-khung [aria-current=\"true\"]");
                }, {t("kho.to_list")} }
                if let Some(name) = picked.clone().filter(|_| sec == Sec::Skills) {
                    SkillRecord { key: "{name}", name, facts: facts.clone(), on_go }
                } else if let (Some(k), Some(this)) = (kho.clone(), this) {
                    Record { key: "{sec:?}-{picked:?}", sec, this, kho: k, facts: facts.clone(), talk, disabled, display, thick, side, said, to_origin, on_go, on_open }
                    {looked_up_by(sec, &facts, on_go)}
                } else if !loading {
                    p { class: NOTE, {t("kho.pick_one")} }
                }
            }
        }
        {toast(talk, disabled)}
    }
}

/// Puts the focus on the heading of the record a person was led to, once it is `there`.
pub(crate) fn use_aim(there: bool) {
    let desk = try_use_context::<Desk>();
    use_effect(use_reactive!(|there| {
        let Some(mut aim) = desk.map(|d| d.aim) else {
            return;
        };
        if there && aim() {
            aim.set(false);
            focus("#kho-ho-so-ten");
        }
    }));
}

/// The panel in the place of the record: add or change a row, or the history.
#[component]
fn Beside(
    sec: Sec,
    /// What its history is asked by, when it has no table.
    ids: Vec<String>,
    name: Option<String>,
    kho: Option<Kho>,
    facts: Facts,
    side: Signal<Option<Side>>,
    talk: Talk,
    disabled: bool,
    display: Display,
    close: Callback<()>,
) -> Element {
    let mut side = side;
    let show = use_callback(move |what: Side| side.set(Some(what)));
    let refused = (talk.refused)();
    let Some(table) = facts.records(sec).and_then(|b| facts.table(b)).cloned() else {
        let name = name.unwrap_or_default();
        if !ids.is_empty() {
            let log = ids_log(&talk.data.read(), &ids);
            return rsx! { LogPanel { columns: vec![], log, refused, disabled, display, act: talk.act, close } };
        }
        // A store from before the IDs: only the name tells.
        let log = kho.map(|k| changes_of(&k, &name)).unwrap_or_default();
        return rsx! {
            Panel {
                title: format!("{}: {name}", t("kho.history")),
                refused,
                close,
                foot: rsx! { button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.back")} } },
                if log.is_empty() {
                    p { class: NOTE, {t("kho.log_none")} }
                }
                for c in log {
                    div { key: "{c.ban}", class: format!("flex flex-col gap-1 {CARD}"),
                        p { class: "break-words", {sentence(&c.viec)} }
                        p { class: NOTE, "{when(&c.luc, &display)} · {c.may}" }
                    }
                }
            }
        };
    };
    match side() {
        Some(Side::Row(row)) => rsx! {
            RowPanel { key: "{row:?}", table, row, refused, disabled, act: talk.act, close, show, bare: true }
        },
        Some(Side::Log(id)) => {
            let key = format!("ls:{}", id.as_ref().map(text).unwrap_or_default());
            let log = answer::<Log>(&talk.data.read(), &key);
            rsx! { LogPanel { columns: table.cot, log, refused, disabled, display, act: talk.act, close } }
        }
        _ => rsx! {},
    }
}

/// The history of every one of these IDs, new lines first; `None` while one is still asked for.
fn ids_log(data: &Map<String, Value>, ids: &[String]) -> Option<Log> {
    let mut all = Log::default();
    for ma in ids {
        for line in answer::<Log>(data, &format!("ls:{ma}"))?.lich_su {
            if !all.lich_su.contains(&line) {
                all.lich_su.push(line);
            }
        }
    }
    all.lich_su.sort_by(|a, b| b.luc.cmp(&a.luc));
    Some(all)
}

/// The changes of the store that name this entry.
fn changes_of(kho: &Kho, name: &str) -> Vec<Change> {
    (kho.lich_su.iter().filter(|c| c.viec.contains(name)))
        .cloned()
        .collect()
}

/// A part of the record: its level, title and what is in it.
pub(crate) fn part(title: &str, level: Option<u8>, body: Element) -> Element {
    rsx! {
        section {
            h3 { {dot(level)} {title} }
            {body}
        }
    }
}

pub(crate) fn nothing(words: &str) -> Element {
    rsx! { p { class: NOTE, {words} } }
}

fn plain(words: String) -> Element {
    rsx! { {words} }
}

/// A small table of the record.
pub(crate) fn grid(heads: Vec<String>, rows: Vec<Vec<Element>>) -> Element {
    rsx! {
        div { class: "overflow-x-auto",
            table {
                thead {
                    tr {
                        for h in heads {
                            th { key: "{h}", scope: "col", {h.clone()} }
                        }
                    }
                }
                tbody {
                    for (i, row) in rows.into_iter().enumerate() {
                        tr { key: "{i}",
                            for (j, cell) in row.into_iter().enumerate() {
                                td { key: "{j}", {cell} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Rows of a table of the store, only these columns.
fn picked_columns(cols: &[Column], keys: &[&str], rows: &[&Row]) -> Element {
    let cols: Vec<&Column> = (keys.iter())
        .filter_map(|k| cols.iter().find(|c| c.ten == *k))
        .collect();
    let cells = |r: &&Row| {
        (cols.iter())
            .map(|c| plain(r.get(&c.ten).map(text).unwrap_or_default()))
            .collect()
    };
    grid(
        cols.iter().map(|c| c.nhan.clone()).collect(),
        rows.iter().map(cells).collect(),
    )
}

/// Words that lead to another entry.
pub(crate) fn link(words: String, to: Go, on_go: Callback<Go>) -> Element {
    rsx! {
        button { class: "kt-lien", r#type: "button", onclick: move |_| on_go.call(to.clone()), {words} }
    }
}

pub(crate) fn head(keys: &[&'static str]) -> Vec<String> {
    keys.iter().map(|k| t(k).to_owned()).collect()
}

/// The thicknesses the bend table has for a material, each once, thin ones first.
fn thicknesses(rows: &[Row]) -> Vec<String> {
    let mut all: Vec<f64> = (rows.iter())
        .filter_map(|r| r.get("do_day")?.as_f64())
        .collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    all.into_iter().map(|d| d.to_string()).collect()
}

/// The laws of these IDs, each once: those of the entry itself, and those of the whole store.
pub(crate) fn laws_of(data: &Map<String, Value>, ids: &[String]) -> (Vec<Row>, Vec<Row>) {
    let mut all = Laws::default();
    for laws in (ids.iter()).filter_map(|ma| answer::<Laws>(data, &format!("lc:{ma}"))) {
        for r in laws.dong {
            if !all.dong.iter().any(|x| x.get("ma_id") == r.get("ma_id")) {
                all.dong.push(r);
            }
        }
    }
    all.split()
}

/// How strict a law is, in words and in the colour that stands for it everywhere.
pub(crate) fn strict_tag(muc: &str) -> Element {
    let tone = match muc {
        "Chặn" => "text-[var(--err)]",
        "Hỏi" => "text-[var(--warn)]",
        _ => "text-[var(--accent-c)]",
    };
    rsx! { span { class: format!("inline-block self-start whitespace-nowrap rounded-md border border-current px-2 text-xs font-semibold {tone}"), {muc} } }
}

/// The laws of the entry, and folded away those that hold for everything.
fn laws_part(
    title: &'static str,
    (own, whole): (Vec<Row>, Vec<Row>),
    on_go: Callback<Go>,
) -> Element {
    if own.is_empty() && whole.is_empty() {
        return rsx! {};
    }
    let left = t("kho.laws_whole").replace("{n}", &whole.len().to_string());
    part(
        t(title),
        Some(4),
        rsx! {
            if own.is_empty() {
                p { class: NOTE, {t("kho.no_rules_own")} }
            } else {
                {rule_table(own, on_go)}
            }
            if !whole.is_empty() {
                details { "data-role": "kho-luat-chung",
                    summary { class: format!("cursor-pointer {NOTE}"), {left} }
                    {rule_table(whole, on_go)}
                }
            }
        },
    )
}

fn rule_table(rules: Vec<Row>, on_go: Callback<Go>) -> Element {
    let cells = |r: Row| {
        let of = |k: &str| r.get(k).map(text).unwrap_or_default();
        let to = Place::new(Sec::Levels, Spot::Sheet(Sheet::Data("luat".into())));
        vec![
            strict_tag(&of("muc")),
            link(of("khi"), (to, Some(of("ma_id"))), on_go),
            plain(of("thi")),
        ]
    };
    grid(
        head(&["kho.c_strict", "kho.c_if", "kho.c_then"]),
        rules.into_iter().map(cells).collect(),
    )
}

/// Everything the store knows about one entry.
#[component]
fn Record(
    sec: Sec,
    this: Entry,
    kho: Kho,
    facts: Facts,
    talk: Talk,
    disabled: bool,
    display: Display,
    thick: Signal<Option<String>>,
    side: Signal<Option<Side>>,
    said: Signal<Option<String>>,
    to_origin: Callback<String>,
    on_go: Callback<Go>,
    on_open: Callback<Open>,
) -> Element {
    let mut side = side;
    let data = talk.data.read();
    let name = this.name(Some(&kho));
    let ids = this.ids();
    let open = use_open(on_go, said);
    let missing = use_callback(move |ma: String| {
        let to = Place::new(Sec::Waiting, Spot::Sheet(Sheet::Missing));
        on_go.call((to, Some(ma)));
    });
    if let Entry::Order(id) = &this {
        let detail = answer::<Detail>(&data, &format!("don:{}", text(id)));
        let Some(detail) = detail else {
            return waiting_for(talk, "kho.order_failed");
        };
        let links: Vec<Vec<Element>> = (kho.quan_he.iter())
            .filter(|r| r.ma == detail.don.ma)
            .map(|r| {
                let code = r.ma_goc.clone();
                vec![
                    rsx! { button { class: "kt-lien", r#type: "button", onclick: move |_| to_origin.call(code.clone()), {r.ma_goc.clone()} } },
                    plain(label_of(&RELS, &r.loai)),
                ]
            })
            .collect();
        return rsx! {
            OrderView { key: "{text(&detail.don.id)}", detail: detail.clone(), disabled, display, act: talk.act, on_origin: to_origin, said, quiet: true }
            if let Some(why) = (talk.refused)().or(said()) {
                p { class: "break-words text-[var(--err)]", role: "alert", {why} }
            }
            if !links.is_empty() {
                {part(t("kho.made_after"), Some(3), grid(head(&["kho.c_origin", "kho.c_type"]), links))}
            }
            if let Some(ma) = detail.don.ma_id.clone().filter(|_| facts.four_levels()) {
                {proof(&data, &[ma], talk, facts.strict, open, missing)}
            }
            {laws_part("kho.level_rules", laws_of(&data, &ids), on_go)}
        };
    }
    let mut laws = laws_of(&data, &ids);
    let about = if sec == Sec::Prices {
        laws.0
            .extend(answer::<Laws>(&data, "lg").map_or(vec![], |l| l.dong));
        "kho.price_rules"
    } else {
        "kho.level_rules"
    };
    let table = facts.records(sec).and_then(|b| facts.table(b)).cloned();
    let edit = {
        let (this, kho) = (this.clone(), kho.clone());
        move |_| match &this {
            Entry::Material(m) => on_open.call(Open::Entry(m.ten.clone())),
            Entry::Company(c) => on_open.call(Open::Entry(c.id())),
            Entry::Group(id) => {
                if let Some(g) = kho.nhom_ct.iter().find(|g| g.id == *id) {
                    on_open.call(Open::Entry(g.row()));
                }
            }
            Entry::Row(r) => {
                side.set(Some(Side::Row(Some(r.clone()))));
                focus("#kho-ben-ten");
            }
            Entry::Order(_) => {}
        }
    };
    let row_id = match &this {
        Entry::Row(r) => r.get("id").cloned(),
        _ => None,
    };
    let title = match (&this, &table) {
        (Entry::Row(r), Some(b)) if name.is_empty() => row_title(b, r),
        _ => name.clone(),
    };
    let why = match &this {
        Entry::Row(r) => waiting_why(r),
        _ => String::new(),
    };
    rsx! {
        header {
            h2 { id: "kho-ho-so-ten", tabindex: "-1", {title} }
            if let Some(ma) = ids.first() {
                IdButton { ma: ma.clone() }
            }
            button { class: SMALL, r#type: "button", "data-role": "kho-lich-su", onclick: move |_| {
                side.set(Some(Side::Log(row_id.clone())));
                focus("#kho-ben-ten");
            }, {t("kho.history")} }
            button { class: SMALL, r#type: "button", "data-role": "kho-sua", onclick: edit, {t("kho.edit")} }
        }
        if !why.is_empty() {
            p { class: "text-[var(--warn)]", {t("kho.need_check")} ": {why}" }
        }
        {facts_of(own_facts(&this, &kho, table.as_ref()))}
        if !ids.is_empty() && facts.four_levels() {
            {proof(&data, &ids, talk, facts.strict, open, missing)}
            if let Some(why) = said() {
                p { class: "break-words text-[var(--err)]", role: "alert", {why} }
            }
        }
        match &this {
            Entry::Material(m) => rsx! {
                if facts.table("be_90").is_some() {
                    {bends_of_material(answer::<Bends>(&data, &format!("be:{}", m.ten)), talk, thick, on_go, &facts)}
                }
                if m.so_tam > 0 {
                    {part(t("kho.rel_plates"), Some(3), rsx! {
                        p { "{m.so_tam} " {t("kho.plate_count")} ". "
                            {link(t("kho.see_plates").to_owned(), (Place::new(Sec::Orders, Spot::Sheet(Sheet::Plates)), Some(m.ten.clone())), on_go)}
                        }
                    })}
                }
            },
            Entry::Row(r) if sec == Sec::Dies => bends_of_die(answer::<Bends>(&data, &format!("be:{}", r.get("ten").map(text).unwrap_or_default())), talk),
            Entry::Row(_) if sec == Sec::Works => work_parts(&data, &name, talk, &kho, &facts, on_go),
            Entry::Company(c) => rsx! {
                {standards(&kho, c)}
                {orders_of(answer::<Orders>(&data, &format!("dk:{}", c.ten)), c, on_go)}
            },
            Entry::Group(id) => match kho.nhom_ct.iter().find(|g| g.id == *id) {
                Some(g) => rsx! {
                    {rule_rows(&kho, g.quy_chuan.iter().map(|q| (None, q)).collect())}
                    {part(t("kho.branch"), None, grid(head(&["kho.c_company", "kho.c_order_count"]), kho.members(g).chain(kho.through(g)).map(|c| vec![link(full_name(c), (Place::new(Sec::Firms, Spot::Main), Some(c.id())), on_go), plain(c.so_don.to_string())]).collect()))}
                },
                None => rsx! {},
            },
            _ => rsx! {},
        }
        {laws_part(about, laws, on_go)}
    }
}

/// An answer that is not here: on its way, or it did not come.
fn waiting_for(talk: Talk, failed: &'static str) -> Element {
    if !talk.settled {
        return rsx! { p { class: NOTE, role: "status", {t("plugintab.loading")} } };
    }
    rsx! {
        p { class: NOTE, {t(failed)} }
        button { class: format!("self-start {SMALL}"), r#type: "button", onclick: move |_| talk.again.call(()), {t("plugintab.retry")} }
    }
}

/// The fields of the entry itself.
fn own_facts(this: &Entry, kho: &Kho, table: Option<&Table>) -> Vec<(String, String)> {
    let some = |v: &Option<String>| v.clone().unwrap_or_default();
    let all: Vec<(&'static str, String)> = match this {
        Entry::Row(r) => return table.map(|b| columns_of(b, r)).unwrap_or_default(),
        Entry::Material(m) => vec![
            ("kho.c_name", m.ten.clone()),
            ("kho.c_grade", some(&m.mac)),
            (
                "kho.c_kind",
                label_of(&KINDS, m.loai.as_deref().unwrap_or_default()),
            ),
            ("kho.c_family", some(&m.ho)),
            ("kho.c_surface", some(&m.be_mat)),
            ("kho.c_cut", some(&m.che_do_cat)),
            ("kho.c_thick", some(&m.do_day)),
            ("kho.c_alias", m.bi_danh.join(", ")),
        ],
        Entry::Company(c) => vec![
            ("kho.c_company", full_name(c)),
            ("kho.c_level", level(c).to_owned()),
            ("kho.level_1", some(&c.cap_1)),
            (
                "kho.firm",
                kho.group_of(c).map(|g| g.ten.clone()).unwrap_or_default(),
            ),
            ("kho.c_merged", other_names(c).join(", ")),
            ("kho.c_order_count", c.so_don.to_string()),
        ],
        Entry::Group(id) => match kho.nhom_ct.iter().find(|g| g.id == *id) {
            Some(g) => vec![
                ("kho.c_level", t("kho.firm").to_owned()),
                ("kho.firm_reading", some(&g.am)),
                ("kho.c_order_count", g.so_don.to_string()),
            ],
            None => vec![],
        },
        Entry::Order(_) => vec![],
    };
    (all.into_iter())
        .map(|(k, v)| (t(k).to_owned(), v))
        .collect()
}

/// "Nguồn và bằng chứng" of each ID. Without any it says what an AI does with the entry, and leads to
/// where a person adds some.
fn proof(
    data: &Map<String, Value>,
    ids: &[String],
    talk: Talk,
    strict: bool,
    open: Callback<Opens>,
    missing: Callback<String>,
) -> Element {
    let one = |ma: &String| {
        let Some(p) = answer::<Proof>(data, &format!("bc:{ma}")) else {
            return waiting_for(talk, "kho.ask_failed");
        };
        let source = p.tu_dong.clone().filter(|s| !s.is_empty());
        let lines: Vec<ProofLine> = (p.bang_chung.into_iter())
            .filter(|b| b.trang_thai != "cu")
            .collect();
        let ma = ma.clone();
        rsx! {
            if ids.len() > 1 {
                p { class: NOTE, {ma.clone()} }
            }
            if source.is_some() || !lines.is_empty() {
                dl { class: "kt-dl",
                    if let Some(s) = source {
                        dt { {t("kho.proof_source")} }
                        dd { {s} }
                    }
                    for b in lines {
                        dt { {b.loai_chu.clone().unwrap_or_else(|| t("kho.proof").to_owned())} }
                        dd { Evidence { line: b, on_open: open } }
                    }
                }
            }
            if !p.co {
                p { class: "font-semibold text-[var(--warn)]", "data-role": "kho-thieu",
                    {t("kho.proof_none")}
                    if strict {
                        " " {t("kho.proof_strict")}
                    }
                }
                button { class: format!("self-start {SMALL}"), r#type: "button", "data-role": "kho-bo-sung", onclick: move |_| missing.call(ma.clone()), {t("kho.bc_add")} }
            }
        }
    };
    let all: Vec<Element> = ids.iter().map(one).collect();
    let body = rsx! {
        for (i, e) in all.into_iter().enumerate() {
            div { key: "{i}", class: "flex flex-col gap-2", {e} }
        }
    };
    part(t("kho.proof_title"), None, body)
}

const BEND_COLUMNS: [&str; 4] = ["denta", "l_min", "z_min", "r_trong"];

/// "Bẻ 90°": choose a thickness, see the dies.
fn bends_of_material(
    bends: Option<Bends>,
    talk: Talk,
    mut thick: Signal<Option<String>>,
    on_go: Callback<Go>,
    facts: &Facts,
) -> Element {
    let title = facts
        .table("be_90")
        .map(|b| b.nhan.clone())
        .unwrap_or_default();
    let group = bends.and_then(|b| b.nhom.into_iter().find(|g| g.bang == "be_90"));
    let body = match group {
        None if !talk.settled => waiting_for(talk, "kho.ask_failed"),
        None => nothing(t("kho.bend_none_material")),
        Some(g) => {
            let all = thicknesses(&g.dong);
            let now = thick()
                .filter(|d| all.contains(d))
                .or(all.first().cloned())
                .unwrap_or_default();
            let rows = (g.dong.iter())
                .filter(|r| {
                    r.get("do_day")
                        .and_then(Value::as_f64)
                        .map(|d| d.to_string())
                        .as_deref()
                        == Some(&now)
                })
                .map(|r| {
                    let die = r.get("khuon").map(text).unwrap_or_default();
                    let known = facts.table("khuon").is_some();
                    let mut cells = vec![if known {
                        link(
                            die.clone(),
                            (Place::new(Sec::Dies, Spot::Main), Some(format!("={die}"))),
                            on_go,
                        )
                    } else {
                        plain(die)
                    }];
                    cells.extend(
                        BEND_COLUMNS
                            .iter()
                            .map(|k| plain(r.get(*k).map(text).unwrap_or_default())),
                    );
                    cells
                })
                .collect();
            let label = |k: &&str| {
                g.cot
                    .iter()
                    .find(|c| c.ten == **k)
                    .map_or_else(|| (**k).to_owned(), |c| c.nhan.clone())
            };
            let heads = ["khuon"].iter().chain(&BEND_COLUMNS).map(label).collect();
            rsx! {
                div { class: "flex flex-wrap gap-1.5", role: "group", "aria-label": t("kho.bend_thick"),
                    for d in all {
                        button {
                            key: "{d}",
                            class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                            r#type: "button",
                            "aria-pressed": (d == now).to_string(),
                            onclick: {
                                let d = d.clone();
                                move |_| thick.set(Some(d.clone()))
                            },
                            "{d} mm"
                        }
                    }
                }
                div { class: "kt-phai", {grid(heads, rows)} }
            }
        }
    };
    part(&title, Some(3), body)
}

fn bends_of_die(bends: Option<Bends>, talk: Talk) -> Element {
    let group = bends.and_then(|b| b.nhom.into_iter().find(|g| g.bang == "be_90"));
    let body = match group {
        None if !talk.settled => waiting_for(talk, "kho.ask_failed"),
        None => nothing(t("kho.bend_none_die")),
        Some(g) => {
            let keys: Vec<&str> = ["loai", "do_day"].into_iter().chain(BEND_COLUMNS).collect();
            let table = picked_columns(&g.cot, &keys, &g.dong.iter().collect::<Vec<_>>());
            rsx! { div { class: "kt-phai", {table} } }
        }
    };
    part(t("kho.bends_of_die"), Some(3), body)
}

/// What hangs on one kind of work.
fn work_parts(
    data: &Map<String, Value>,
    name: &str,
    talk: Talk,
    kho: &Kho,
    facts: &Facts,
    on_go: Callback<Go>,
) -> Element {
    let Some(r) = answer::<Related>(data, &format!("cd:{name}")) else {
        return waiting_for(talk, "kho.ask_failed");
    };
    let of = |v: &Value, k: &str| text(&v[k]);
    let limits = (r.gioi_han.iter())
        .map(|g| {
            let n = of(g, "gia_tri");
            let n = if n.is_empty() {
                t("kho.no_number").to_owned()
            } else {
                format!("{n} {}", of(g, "don_vi"))
            };
            vec![plain(of(g, "ten")), plain(n)]
        })
        .collect::<Vec<_>>();
    let rules = (r.quy_chuan.iter())
        .map(|q| {
            let who = of(q, "cong_ty");
            let known = kho.company(&who).is_some() || kho.group(&who).is_some();
            let cell = if known {
                link(
                    who.clone(),
                    (Place::new(Sec::Firms, Spot::Main), Some(who)),
                    on_go,
                )
            } else {
                plain(who)
            };
            vec![cell, plain(of(q, "noi_dung"))]
        })
        .collect::<Vec<_>>();
    let (kinds, prices): (Vec<_>, Vec<_>) = r.gia.iter().partition(|p| p.bang == PRICE_KINDS);
    let kinds: Vec<_> = (kinds.iter())
        .flat_map(|p| p.dong.as_array().into_iter().flatten())
        .map(|k| {
            let to = (Place::new(Sec::Prices, Spot::Main), Some(of(k, "id")));
            let cells = ["nhanh", "don_vi"].map(|c| plain(of(k, c)));
            let mut all = vec![link(of(k, "ten"), to, on_go)];
            all.extend(cells);
            all
        })
        .collect();
    let prices: Vec<String> = prices.iter().flat_map(|p| p.lines()).collect();
    let words = answer::<Rows>(data, &format!("tn:{name}")).unwrap_or_default();
    let word_cols = facts
        .table("thuat_ngu")
        .map(|b| b.cot.clone())
        .unwrap_or_default();
    rsx! {
        if !limits.is_empty() {
            {part(t("kho.rel_limits"), Some(3), grid(head(&["kho.c_limit", "kho.c_value"]), limits))}
        }
        {part(t("kho.rel_customer_rules"), Some(4), if rules.is_empty() { nothing(t("kho.rel_rules_none")) } else { grid(head(&["kho.c_company", "kho.c_content"]), rules) })}
        if !kinds.is_empty() {
            {part(t("kho.price_kinds"), Some(1), grid(head(&["kho.c_name", "kho.c_price_branch", "kho.c_unit"]), kinds))}
        }
        if !prices.is_empty() {
            {part(t("kho.rel_prices"), Some(3), rsx! { ul { for (i, p) in prices.into_iter().enumerate() { li { key: "{i}", {p} } } } })}
        }
        if !r.tam.is_empty() {
            {part(t("kho.rel_plates"), Some(3), rsx! {
                ul { for (i, p) in r.tam.iter().enumerate() { li { key: "{i}", {summary(p)} } } }
                if r.so_tam > r.tam.len() as u64 {
                    p { class: NOTE, "{r.so_tam} " {t("kho.rel_total")} }
                }
            })}
        }
        if !words.dong.is_empty() {
            {part(t("kho.usual_words"), Some(1), picked_columns(&word_cols, &["ten", "nghia", "goi_khac"], &words.dong.iter().collect::<Vec<_>>()))}
        }
    }
}

/// Every standard an order of this company follows, its own first.
fn standards(kho: &Kho, c: &Company) -> Element {
    let own = c.quy_chuan.iter().map(|q| (None, q));
    let group = kho.group_of(c);
    let firm = group
        .into_iter()
        .flat_map(|g| g.quy_chuan.iter().map(|q| (Some(g.ten.clone()), q)));
    // In a group the branch depends on the order: only what all of them share is shown.
    let up = kho.above(c).filter(|_| group.is_none());
    let above = up
        .into_iter()
        .flat_map(|u| u.quy_chuan.iter().map(|q| (Some(full_name(u)), q)));
    rule_rows(kho, own.chain(firm).chain(above).collect())
}

/// Standards, and whose they are when they are not the entry's own.
fn rule_rows(kho: &Kho, all: Vec<(Option<String>, &ahw_core::plugin_kho::Rule)>) -> Element {
    let ids = kho.by_id();
    let shared = all.iter().any(|r| r.0.is_some());
    let mut heads = head(&["kho.c_about", "kho.c_content", "kho.c_basis"]);
    if shared {
        heads.push(t("kho.c_whose").to_owned());
    }
    let rows = (all.into_iter())
        .map(|(whose, q)| {
            let mut cells = vec![
                plain(label_of(&GROUPS, &q.nhom)),
                rsx! {
                    {q.noi_dung.clone()}
                    if ids {
                        div { class: "mt-1", IdButton { ma: format!("L-QC-{:04}", q.id), short: true } }
                    }
                },
                plain(q.can_cu.clone()),
            ];
            if shared {
                cells.push(plain(whose.unwrap_or_default()));
            }
            cells
        })
        .collect::<Vec<_>>();
    let body = if rows.is_empty() {
        nothing(t("kho.standards_none"))
    } else {
        grid(heads, rows)
    };
    part(t("kho.standards"), Some(4), body)
}

/// The finished orders of a company. The search finds parts of names, so the names are compared here.
fn orders_of(all: Option<Orders>, c: &Company, on_go: Callback<Go>) -> Element {
    let rows: Vec<Vec<Element>> = (all.iter().flat_map(|a| &a.don))
        .filter(|o| o.khach.split('›').any(|n| c.is_called(n)))
        .map(|o| {
            let to = (Place::new(Sec::Orders, Spot::Main), Some(text(&o.id)));
            vec![link(o.ma.clone(), to, on_go), plain(o.so_tam.to_string())]
        })
        .collect();
    if rows.is_empty() {
        return rsx! {};
    }
    part(
        t("kho.done_orders"),
        Some(3),
        grid(head(&["kho.c_order", "kho.c_plates"]), rows),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_muc::tests::{data, kho};
    use ahw_core::format::DateFormat;

    /// The record of one entry over these answers.
    fn record(sec: Sec, id: &str, answers: Value) -> String {
        #[component]
        fn Draw(sec: Sec, this: Entry, answers: Value) -> Element {
            let none = use_callback(|()| {});
            let mut talk = use_kept_talk(vec![], None, 0, false, EventHandler::default(), none);
            use_hook(|| {
                talk.data
                    .write()
                    .extend(answers.as_object().unwrap().clone())
            });
            let (thick, side, said) = (
                use_signal(|| None),
                use_signal(|| None),
                use_signal(|| None),
            );
            let to_origin = use_callback(|_: String| {});
            let on_go = use_callback(|_: Go| {});
            let on_open = use_callback(|_: Open| {});
            let display = Display {
                offset_min: 0,
                date: DateFormat::Dmy,
            };
            rsx! { Record { sec, this, kho: kho(), facts: Facts::read(&data()), talk, disabled: false, display, thick, side, said, to_origin, on_go, on_open } }
        }
        let this = entry(sec, id, &kho(), &Facts::read(&data())).unwrap();
        let mut dom = VirtualDom::new_with_props(Draw, DrawProps { sec, this, answers });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    fn bends() -> Value {
        let cot: Vec<Value> = [
            ("loai", "Loại bẻ"),
            ("do_day", "Độ dày"),
            ("khuon", "Khuôn"),
            ("denta", "Denta bẻ"),
            ("l_min", "L nhỏ nhất"),
        ]
        .map(|(a, b)| json!({ "ten": a, "nhan": b, "kieu": "so" }))
        .into();
        json!({ "nhom": [{ "bang": "be_90", "nhan": "Bẻ 90°", "cot": cot, "dong": [
            { "loai": "SUS", "do_day": 2.0, "khuon": "V12", "denta": 3.4, "l_min": 9 },
            { "loai": "SUS", "do_day": 1.5, "khuon": "V8", "denta": 2.6, "l_min": 6 }] }] })
    }

    #[test]
    fn kn_7_a_material_shows_its_numbers_bends_evidence_and_rules() {
        let rules = json!({ "dong": [
            { "ma": "VL-01", "ma_id": "L-VL-01", "khi": "Cách viết lạ", "thi": "Hỏi người", "muc": "Hỏi", "qua": "Vật liệu" }] });
        let h = record(
            Sec::Materials,
            "SUS304 2B",
            json!({
            "bc:T-VL-0001": { "co": false }, "be:SUS304 2B": bends(), "lc:T-VL-0001": rules }),
        );
        holds(
            &h,
            &[
                "Cấp 1, Tên gọi: T-VL-0001",
                "Inox",
                t("kho.proof_none"),
                t("kho.proof_strict"),
                "1.5 mm",
                "2 mm",
                "V8",
                "2.6",
                "Cách viết lạ",
                "kho-sua",
                "kho-lich-su",
            ],
        );
        // The thinnest is chosen first; the rules of the dies are not about a material.
        assert!(!h.contains("V12") && !h.contains("Hiểu là khuôn V"), "{h}");
        assert_eq!(h.matches("aria-pressed=\"true\"").count(), 1, "{h}");
    }

    /// The laws come from the store by the ID of the row, for every kind of record; the ones about
    /// everything are folded below.
    #[test]
    fn a_record_shows_its_own_laws_first_and_folds_those_of_the_whole_store() {
        let facts = Facts::read(&crate::plugin_kho_cap::tests::coded());
        for (sec, id) in [
            (Sec::Materials, "SUS304 2B"),
            (Sec::Firms, "Khách A › Cuối"),
            (Sec::Dies, "2"),
            (Sec::Works, "2"),
            (Sec::Orders, "7"),
        ] {
            let kho = crate::plugin_kho_cap::tests::firms();
            let this = entry(sec, id, &kho, &facts).unwrap();
            let all = record_queries(sec, &this, &facts);
            let asked = |k: String| all.iter().any(|q| q["khoa"] == k);
            // The test rows of the works have no IDs, as those of an older store.
            assert_eq!(this.ids().is_empty(), sec == Sec::Works, "{this:?}");
            for ma in this.ids() {
                assert!(asked(format!("lc:{ma}")), "{ma}: {all:?}");
            }
            assert!(!asked("rows:luat:0".into()), "{all:?}");
        }
        let law = |ma: &str, qua: &str| json!({ "ma": ma, "ma_id": format!("L-{ma}"), "khi": format!("Khi {ma}"), "thi": "Hỏi người", "muc": "Hỏi", "qua": qua });
        let laws = json!({ "dong": [law("GC-07", "Khuôn V"), law("AI-01", "Cả kho"), law("AI-02", "Cả kho")] });
        let h = record(Sec::Dies, "2", json!({ "lc:D-KN-0002": laws }));
        let (own, fold) = (
            h.find("Khi GC-07").unwrap(),
            h.find("<details data-role=\"kho-luat-chung\"").unwrap(),
        );
        assert!(own < fold && fold < h.find("Khi AI-01").unwrap(), "{h}");
        holds(&h, &["Luật của cả kho (2)"]);
        let laws = json!({ "dong": [law("AI-01", "Cả kho")] });
        let h = record(Sec::Dies, "2", json!({ "lc:D-KN-0002": laws }));
        holds(&h, &[t("kho.no_rules_own"), "Luật của cả kho (1)"]);
        // Two IDs of one company have the same laws once.
        let ids = ["T-KH2-0001".to_owned(), "T-KH2-0002".to_owned()];
        let one = json!({ "dong": [law("KH-01", "Khách"), law("AI-01", "Cả kho")] });
        let data = json!({ "lc:T-KH2-0001": one, "lc:T-KH2-0002": one });
        let (own, whole) = laws_of(data.as_object().unwrap(), &ids);
        assert_eq!((own.len(), whole.len()), (1, 1));
    }

    #[test]
    fn kn_7_dies_works_and_companies_have_their_own_parts() {
        let h = record(
            Sec::Dies,
            "2",
            json!({ "be:V12": bends(), "bc:D-KN-0002": { "co": true, "tu_dong": "Bảng gốc của xưởng" } }),
        );
        holds(
            &h,
            &[
                "V12",
                "D-KN-0002",
                "Tấm dày",
                t("kho.bends_of_die"),
                "Bảng gốc của xưởng",
            ],
        );
        assert!(!h.contains(t("kho.proof_none")), "{h}");
        let h = record(
            Sec::Works,
            "2",
            json!({
            "cd:Khoan": { "gioi_han": [{ "ten": "Lỗ nhỏ nhất", "gia_tri": null }], "quy_chuan": [{ "cong_ty": "Khách A", "noi_dung": "Không khoan mồi" }], "tam": [{ "ma": "900112", "ten": "T-1" }], "so_tam": 60 },
            "tn:Khoan": { "dong": [{ "ten": "穴", "nghia": "Lỗ" }] } }),
        );
        holds(
            &h,
            &[
                "Lỗ nhỏ nhất",
                t("kho.no_number"),
                "Không khoan mồi",
                "900112",
                "60 ",
                t("kho.usual_words"),
                "穴",
            ],
        );
        let h = record(
            Sec::Firms,
            "Khách A › Cuối",
            json!({
            "dk:Cuối": { "don": [{ "id": 4, "ma": "900113", "khach": "Khách A › Cuối", "so_tam": 2 }, { "id": 5, "ma": "900114", "khach": "Cuối kỳ", "so_tam": 1 }] } }),
        );
        // Its level 1 has a standard that counts for it too.
        holds(&h, &["V lớn hơn", t("kho.c_whose"), "Khách A", "900113"]);
        assert!(!h.contains("900114"), "{h}");
        let h = record(Sec::Firms, "nhom:3", json!({}));
        holds(&h, &["T-NCT-0003", "Hãng N", "Nhánh 1", "V lớn hơn"]);
    }

    /// G18i 6.4: the kinds of price of a kind of work stand in a table that leads to them.
    #[test]
    fn a_kind_of_work_names_the_kinds_of_price_it_is_counted_by() {
        let kinds = json!({ "bang": "phan_loai_gia", "nhan": "Phân loại giá", "cot": [{ "ten": "ten", "nhan": "Tên", "kieu": "chu" }],
            "dong": [{ "id": 13, "ma_id": "T-PLG-0013", "ten": "Lỗ nhỏ", "nhanh": "Thành phần tiền", "don_vi": "¥ một lỗ", "nghia": "Dài dòng" }] });
        let other = json!({ "nhan": "Hệ số gia công", "dong": [{ "ten": "Khoan", "he_so": 1.1 }] });
        let h = record(
            Sec::Works,
            "2",
            json!({ "cd:Khoan": { "gia": [kinds, other] } }),
        );
        let (_, h) = h
            .split_once("Phân loại giá</h3>")
            .expect("a part of its own");
        let (kinds, rest) = h.split_once("</section>").unwrap();
        holds(
            kinds,
            &[
                "Tên chuẩn",
                "Nhánh",
                "Đơn vị",
                "class=\"kt-lien\"",
                "Lỗ nhỏ",
                "Thành phần tiền",
                "¥ một lỗ",
            ],
        );
        assert!(!h.contains("Dài dòng"), "{h}");
        holds(rest, &["Hệ số gia công: "]);
    }

    /// A person led to an order: its heading takes the focus once the order is there, not before.
    #[test]
    fn the_heading_of_a_record_takes_the_focus_when_it_is_there() {
        thread_local! {
            static LEFT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
        }
        fn app(come: bool) -> Element {
            let desk = crate::plugin_kho_bc::tests::desk("An");
            let mut aim = desk.aim;
            use_hook(|| aim.set(true));
            let there = come;
            use_aim(there);
            LEFT.set(aim());
            rsx! {}
        }
        crate::hands::Page::new(|| app(false));
        assert!(LEFT.get());
        crate::hands::Page::new(|| app(true));
        assert!(!LEFT.get());
    }

    /// A level 2 company of two branches has two IDs: one history, each line once.
    #[test]
    fn the_history_of_two_ids_is_one_list_with_the_new_lines_first() {
        let ids = ["T-KH2-0001".to_owned(), "T-KH2-0002".to_owned()];
        let line = |luc: &str| json!({ "luc": luc, "viec": "đặt tên" });
        let mut data = Map::new();
        data.insert(
            "ls:T-KH2-0001".into(),
            json!({ "lich_su": [line("2026-01-03"), line("2026-01-01")] }),
        );
        assert_eq!(ids_log(&data, &ids), None);
        data.insert(
            "ls:T-KH2-0002".into(),
            json!({ "lich_su": [line("2026-01-04"), line("2026-01-01")] }),
        );
        let log = ids_log(&data, &ids).unwrap();
        let days: Vec<&str> = log.lich_su.iter().map(|e| e.luc.as_str()).collect();
        assert_eq!(days, ["2026-01-04", "2026-01-03", "2026-01-01"]);
    }

    #[test]
    fn kn_33_a_record_opens_its_evidence_or_leads_to_what_is_missing() {
        let line = json!({ "loai": "don", "loai_chu": "Tin Teams hoặc tệp của đơn", "goi": "Đơn 900112, tin 4", "trang_thai": "du", "doi_nguon": true, "mo": { "id_don": 7, "tin": 4 } });
        let h = record(
            Sec::Dies,
            "2",
            json!({ "bc:D-KN-0002": { "co": true, "bang_chung": [line] } }),
        );
        holds(&h, &["Đơn 900112, tin 4", "Nguồn đã đổi", "Mở tin"]);
        assert!(!h.contains("kho-bo-sung"), "{h}");
        let h = record(Sec::Dies, "2", json!({ "bc:D-KN-0002": { "co": false } }));
        holds(&h, &["kho-bo-sung", "Bổ sung bằng chứng"]);
    }

    #[test]
    fn the_entry_is_the_picked_one_then_the_one_searched_for() {
        let item = |id: &str, name: &str| Item {
            id: id.into(),
            name: name.into(),
            ..Item::default()
        };
        let all = [item("1", "V8"), item("2", "V12"), item("3", "V16")];
        let got = |pick, find| chosen(&all, pick, find).unwrap();
        assert_eq!(got(Some("2"), ""), "2");
        assert_eq!(got(Some("=V16"), ""), "3");
        assert_eq!(
            (got(Some("9"), ""), got(None, "V12")),
            ("1".into(), "2".into())
        );
        assert_eq!(chosen(&[], Some("1"), ""), None);
    }
}
