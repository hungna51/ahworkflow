//! G18h: the editable data tables of the knowledge store (work, prices, terms, cases), laid out by
//! the columns the server names. Also how a data screen talks to the server: it says which queries
//! it needs, and asks again whenever they change.

use ahw_core::format::{Display, fmt_datetime};
use ahw_core::plugin_kho::{Done, Kho};
use ahw_core::plugin_kho_du::{
    Bends, Column, DATA, Diff, Log, PAGE, Related, Row, Rows, Table, Tables, answer, ask_stdin,
    differences, page_words, query, summary, text, typed, view_args,
};
use dioxus::prelude::*;
use serde_json::{Map, Value, json};
use std::time::Duration;

use crate::plugin_kho::{
    Act, BOX, BTN, CARD, COMPANIES, Choice, Field, LABEL, MAIN, MATERIALS, MINOR, NOTE, Panel,
    SMALL, Toast, Wrong, focus, focus_row, say, sentence,
};
use crate::plugin_kho_bc::{AskBox, Desk, ProofBox, trace, use_ask, use_proof};
use crate::plugin_kho_cap::IdButton;
use crate::plugin_kho_gia::{cell, not_counted};
use crate::plugin_kho_luoi::{BendGrid, Kinds, kinds};
use crate::plugin_kho_muc::{Facts, whole_table};
use crate::plugin_tab::{Run, Target};
use crate::strings::t;

/// What a data screen asked and got.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Talk {
    /// The answers by the name of their query.
    pub data: Signal<Map<String, Value>>,
    /// The queries have been answered (or failed) as they are now.
    pub settled: bool,
    /// The last run did not come back; the tab says why above the lists.
    pub lost: Signal<bool>,
    /// Why the store refused.
    pub refused: Signal<Option<String>>,
    /// The change just made, shown for a moment with its undo.
    pub done: Signal<Option<Done>>,
    /// The tool that made it.
    pub by: Signal<&'static str>,
    /// Sends one change, with the queries behind it.
    pub act: Callback<(&'static str, Value)>,
    /// Asks the same queries once more.
    pub again: Callback<()>,
}

/// Keeps the answers for `wanted`: asks when they differ from what was last asked and no run is busy.
/// `made` runs after a change the store took.
pub(crate) fn use_talk(
    wanted: Vec<Value>,
    kho: Option<&Kho>,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    made: Callback<()>,
) -> Talk {
    talk(wanted, kho, rev, disabled, run, made, false)
}

/// The same, but an answer is kept until the store changes: only what was not asked yet is asked.
/// Each query needs a name of its own.
pub(crate) fn use_kept_talk(
    wanted: Vec<Value>,
    kho: Option<&Kho>,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    made: Callback<()>,
) -> Talk {
    talk(wanted, kho, rev, disabled, run, made, true)
}

/// The queries to send now.
fn unasked(wanted: &[Value], asked: Option<&Vec<Value>>, keep: bool) -> Vec<Value> {
    match asked {
        Some(all) if keep => (wanted.iter().filter(|q| !all.contains(q)).cloned()).collect(),
        Some(all) if all == wanted => vec![],
        _ => wanted.to_vec(),
    }
}

fn talk(
    wanted: Vec<Value>,
    kho: Option<&Kho>,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    made: Callback<()>,
    keep: bool,
) -> Talk {
    let mut data = use_signal(Map::new);
    let mut have: Signal<Option<Vec<Value>>> = use_signal(|| None);
    let mut sent: Signal<Option<(u32, Vec<Value>)>> = use_signal(|| None);
    let mut lost = use_signal(|| false);
    let mut refused: Signal<Option<String>> = use_signal(|| None);
    let mut done: Signal<Option<Done>> = use_signal(|| None);
    let mut by = use_signal(|| DATA);
    let send = use_callback(move |stdin: Value| {
        run.call(Run {
            section: None,
            target: Target::Query(stdin),
            values: vec![],
        });
    });
    let change = {
        let wanted = wanted.clone();
        use_callback(move |(tool, args, _): Act| {
            refused.set(None);
            done.set(None);
            by.set(tool);
            sent.set(Some((rev, wanted.clone())));
            send.call(ask_stdin(&wanted, Some((tool, args))));
        })
    };
    let desk = try_use_context::<Desk>();
    let act = use_callback(move |(tool, args): (&'static str, Value)| match desk {
        Some(d) => d.send((tool, args, None), change),
        None => change.call((tool, args, None)),
    });
    let again = use_callback(move |()| {
        lost.set(false);
        have.set(None);
    });
    let said = kho.map(|k| (k.hoi.clone(), k.loi.clone(), k.xong.clone()));
    let ready = kho.is_some() && !disabled;
    let asked = have();
    let settled = asked.is_some() && unasked(&wanted, asked.as_ref(), keep).is_empty();
    // Its own answer is taken even while it has to wait: the next one belongs to somebody else.
    let here = kho.is_some();
    use_effect(use_reactive!(|(wanted, ready, rev, said, asked)| {
        let came = here && sent.peek().as_ref().is_some_and(|s| s.0 != rev);
        if !ready && !came {
            return;
        }
        let Some((at, queries)) = sent.take() else {
            let new = unasked(&wanted, asked.as_ref(), keep);
            if !new.is_empty() {
                refused.set(None);
                let stdin = ask_stdin(&new, None);
                let kept = asked.filter(|_| keep).unwrap_or_default();
                sent.set(Some((rev, [kept, new].concat())));
                send.call(stdin);
            }
            return;
        };
        have.set(Some(queries));
        lost.set(at == rev);
        if at == rev {
            return;
        }
        let (answers, why, made_now) = said.unwrap_or_default();
        match answers {
            Some(a) => data.write().extend(a),
            // A plugin from before G18h answers with the whole store and no `hoi`.
            None => return refused.set(Some(t("kho.old_plugin").to_owned())),
        }
        if why.is_some() {
            return refused.set(why);
        }
        if let Some(d) = made_now {
            let key = (d.su, d.viec.clone());
            done.set(Some(d));
            made.call(());
            spawn(async move {
                tokio::time::sleep(Duration::from_secs(8)).await;
                if done
                    .peek()
                    .as_ref()
                    .is_some_and(|d| (d.su, d.viec.clone()) == key)
                {
                    done.set(None);
                }
            });
        }
    }));
    Talk {
        data,
        settled,
        lost,
        refused,
        done,
        by,
        act,
        again,
    }
}

/// The toast of the change just made; a data change is undone by its history id.
pub(crate) fn toast(talk: Talk, disabled: bool) -> Element {
    toast_of(DATA, talk, disabled)
}

/// The same where `tool` is what takes the change back.
pub(crate) fn toast_of(tool: &'static str, talk: Talk, disabled: bool) -> Element {
    let Some(d) = talk.done.read().clone() else {
        return rsx! {};
    };
    let su = d.su;
    rsx! {
        Toast {
            what: sentence(&d.viec),
            disabled,
            undo: (su > 0).then(|| Callback::new(move |()| talk.act.call((tool, json!({ "hanh_dong": "hoan-tac", "su": su }))))),
        }
    }
}

/// The text of the search box, a moment after the last key.
pub(crate) fn use_settled_text(typed: Signal<String>, set: Callback<String>) {
    let now = typed();
    use_effect(use_reactive!(|now| {
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            if *typed.peek() == now {
                set.call(now);
            }
        });
    }));
}

/// Previous and next page.
#[component]
pub(crate) fn Pager(from: u64, shown: usize, total: u64, turn: Callback<u64>) -> Element {
    rsx! {
        div { class: "flex shrink-0 items-center justify-end gap-2",
            span { class: NOTE, role: "status", {page_words(from, shown, total)} }
            button { class: SMALL, r#type: "button", "data-role": "kho-trang-truoc", disabled: from == 0, onclick: move |_| turn.call(from.saturating_sub(PAGE)), {t("kho.prev")} }
            button { class: SMALL, r#type: "button", "data-role": "kho-trang-sau", disabled: from + PAGE >= total, onclick: move |_| turn.call(from + PAGE), {t("kho.next")} }
        }
    }
}

/// An empty, loading or failed list: what it is and what to do.
#[component]
pub(crate) fn Note(
    words: String,
    #[props(default)] loading: bool,
    on_retry: Option<Callback<()>>,
) -> Element {
    rsx! {
        div { class: "px-5 py-12 text-center", "data-role": "kho-trong",
            p { class: "mx-auto max-w-[52ch] text-[var(--text-muted)]", role: if loading { "status" } else { "note" }, {words} }
            if let Some(retry) = on_retry {
                button { class: format!("mt-3 {MAIN}"), r#type: "button", onclick: move |_| retry.call(()), {t("plugintab.retry")} }
            }
        }
    }
}

/// Which tables a tab shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Work,
    Prices,
    Terms,
    Cases,
    /// The two lists opened from the materials: surfaces and sheet sizes.
    Surfaces,
    Sizes,
    /// Relations, kinds, properties and rules: the store checks them, here they are only shown.
    Defs,
    /// What the store reads from the finished orders.
    Seen,
}

impl Group {
    pub(crate) fn of(table: &Table) -> Group {
        let all = [
            Group::Prices,
            Group::Terms,
            Group::Cases,
            Group::Surfaces,
            Group::Sizes,
            Group::Defs,
            Group::Seen,
        ];
        (all.into_iter().find(|g| g.holds(table))).unwrap_or(Group::Work)
    }

    fn holds(self, table: &Table) -> bool {
        match self {
            Group::Work => table.muc == "gia_cong",
            Group::Prices => table.muc == "gia",
            Group::Terms => table.ten == "thuat_ngu",
            Group::Cases => table.ten == "truong_hop" || table.ten == "loi_don",
            Group::Surfaces => table.muc == "vat_lieu" && table.ten == "be_mat",
            Group::Sizes => table.muc == "vat_lieu" && table.ten == "kho_vat_lieu",
            Group::Defs => table.muc == "dinh_nghia",
            Group::Seen => table.read_only(),
        }
    }

    fn about(self) -> &'static str {
        t(match self {
            Group::Work => "kho.work_about",
            Group::Prices => "kho.prices_about",
            Group::Terms => "kho.terms_about",
            Group::Cases => "kho.cases_about",
            Group::Surfaces => "kho.surfaces_about",
            Group::Sizes => "kho.sizes_about",
            Group::Defs => "kho.defs_about",
            Group::Seen => "kho.seen_about",
        })
    }

    fn read_only(self) -> bool {
        matches!(self, Group::Defs | Group::Seen)
    }

    /// Prices and bend numbers are not read by CAD or the web yet.
    fn not_read_yet(self) -> bool {
        matches!(self, Group::Work | Group::Prices)
    }
}

/// The table that also stands as a grid.
const GRID: &str = "be_90";

/// The panel of a table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Side {
    /// `None` adds one.
    Row(Option<Row>),
    /// The history of one row, or of the table.
    Log(Option<Value>),
    /// What hangs on this kind of work.
    Related(String),
    /// The bend numbers of one die.
    Die(String),
}

/// The id of a row as the list marks it; the views have only IDs.
pub(crate) fn key_of(row: &Row) -> String {
    (row.get("id").or(row.get("ma_id")))
        .map(text)
        .unwrap_or_default()
}

/// Why a row waits for a person.
pub(crate) fn waiting_why(row: &Row) -> String {
    row.get("can_xac_nhan").map(text).unwrap_or_default()
}

/// The row with this ID among those the table shows, and where its page starts.
fn stands_at(all: &[Row], only: Option<&Value>, ma: &str) -> Option<(u64, Row)> {
    let mine = |r: &&Row| {
        (only.iter().filter_map(|o| o.as_object()).flatten())
            .all(|(k, v)| r.get(k).unwrap_or(&Value::Null) == v)
    };
    let is = |r: &Row| r.get("ma_id").map(text).as_deref() == Some(ma);
    let (i, row) = all.iter().filter(mine).enumerate().find(|r| is(r.1))?;
    Some((i as u64 / PAGE * PAGE, row.clone()))
}

#[component]
pub fn KhoData(
    group: Group,
    kho: Option<Kho>,
    rev: u32,
    disabled: bool,
    display: Display,
    run: EventHandler<Run>,
    /// This table alone, without the buttons of the others.
    #[props(default)]
    one: Option<String>,
    /// Only the rows with these values.
    #[props(default)]
    only: Option<Value>,
    /// What the search starts with.
    #[props(default)]
    start: String,
    /// The ID of the row to open first, on the page it stands on.
    #[props(default)]
    row: Option<String>,
    on_made: Option<Callback<()>>,
    /// Opens the record a row of a view belongs to, by the ID of the row.
    on_record: Option<Callback<String>>,
    /// Its heading.
    children: Element,
) -> Element {
    let mut table: Signal<Option<String>> = use_signal(|| None);
    let first = start.clone();
    let mut box_text = use_signal(|| first);
    let mut find = use_signal(|| start);
    let mut waiting = use_signal(|| false);
    let mut from = use_signal(|| 0u64);
    // The bend numbers stand as a grid, unless a link leads to one row of them.
    let mut as_grid = use_signal(|| one.as_deref() == Some(GRID) && find.peek().is_empty());
    let mut kind = use_signal(String::new);
    let mut open: Signal<Option<Side>> = use_signal(|| None);
    let mut seek = use_signal(|| row);
    // The first answer names the tables; the one to show is known from then on.
    let mut known: Signal<Vec<Table>> = use_signal(Vec::new);
    let tables: Vec<Table> = known.read().clone();
    let now: Option<Table> = (table().as_ref())
        .and_then(|n| tables.iter().find(|t| &t.ten == n))
        .or(tables.first())
        .cloned();
    let now_name = now.as_ref().map(|b| b.ten.clone());
    let mut wanted = vec![query("ds", DATA, json!({ "hanh_dong": "ds" }))];
    if let Some(b) = &now {
        let mut args = view_args(&b.ten, &find.read(), waiting(), from());
        if let Some(only) = &only {
            args["loc"] = only.clone();
        }
        if as_grid() || seek.read().is_some() {
            wanted.extend(whole_table(&b.ten, b.so_dong));
        } else {
            wanted.push(query("xem", DATA, args));
        }
        match &*open.read() {
            Some(Side::Log(id)) => {
                let mut a = json!({ "hanh_dong": "lich-su", "bang": b.ten, "gioi_han": PAGE });
                if let Some(id) = id {
                    a["id"] = id.clone();
                }
                wanted.push(query("lich-su", DATA, a));
            }
            Some(Side::Related(ten)) => {
                let a = json!({ "hanh_dong": "cong-doan", "ten": ten });
                wanted.push(query("cong-doan", DATA, a));
            }
            Some(Side::Die(ten)) => {
                let a = json!({ "hanh_dong": "be", "khuon": ten });
                wanted.push(query("be", DATA, a));
            }
            _ => {}
        }
    }
    let close = use_callback(move |()| match open.take() {
        Some(Side::Row(Some(row))) => focus_row(&key_of(&row)),
        _ => focus("#kho-khung"),
    });
    let made = use_callback(move |()| {
        if open.peek().is_some() {
            close.call(());
        }
        if let Some(f) = on_made {
            f.call(());
        }
    });
    let mut talk = use_talk(wanted, kho.as_ref(), rev, disabled, run, made);
    let listed: Option<Vec<Table>> = answer::<Tables>(&talk.data.read(), "ds").map(|all| {
        let mine = |t: &Table| one.as_ref().map_or(group.holds(t), |o| *o == t.ten);
        all.bang.into_iter().filter(mine).collect()
    });
    use_effect(use_reactive!(|listed| {
        if let Some(l) = listed
            && *known.peek() != l
        {
            known.set(l);
        }
    }));
    use_settled_text(
        box_text,
        use_callback(move |s: String| {
            if *find.peek() != s {
                find.set(s);
                from.set(0);
            }
        }),
    );
    // The row a link leads to: the store searches no IDs, so its place is counted here.
    let sought = seek
        .read()
        .clone()
        .filter(|_| talk.settled && now.is_some());
    use_effect(use_reactive!(|(sought, only, now_name)| {
        let Some(ma) = sought else { return };
        let all = Facts::read(&talk.data.peek());
        let table = now_name.unwrap_or_default();
        if let Some((page, row)) = stands_at(all.rows(&table), only.as_ref(), &ma) {
            from.set(page);
            kind.set(row.get("loai").map(text).unwrap_or_default());
            open.set(Some(Side::Row(Some(row))));
            focus("#kho-ben-ten");
        }
        seek.set(None);
    }));
    let show = use_callback(move |what: Side| {
        // The answer of another row is not this one's.
        talk.data.write().remove("lich-su");
        talk.data.write().remove("cong-doan");
        talk.data.write().remove("be");
        talk.refused.set(None);
        let first = match &what {
            Side::Row(None) => "#kho-ben [data-o]",
            _ => "#kho-ben-ten",
        };
        open.set(Some(what));
        focus(first);
    });
    let mut choose = move |ten: String| {
        table.set(Some(ten));
        from.set(0);
        waiting.set(false);
        box_text.set(String::new());
        find.set(String::new());
        open.set(None);
    };
    let rows: Option<Rows> = answer::<Rows>(&talk.data.read(), "xem")
        .filter(|r| now.as_ref().is_some_and(|b| b.ten == r.bang));
    let cells: Option<Vec<Row>> = (as_grid() && now.is_some())
        .then(|| Facts::read(&talk.data.read()).rows(GRID).to_vec())
        .filter(|r| talk.settled || !r.is_empty());
    let all_kinds = kinds(cells.as_deref().unwrap_or_default());
    let kind_now = Some(kind())
        .filter(|k| all_kinds.contains(k))
        .or(all_kinds.first().cloned())
        .unwrap_or_default();
    let filtered = waiting() || !find.read().is_empty();
    let asked = answer::<Tables>(&talk.data.read(), "ds").is_some();
    rsx! {
        section { class: "flex min-w-0 flex-1 flex-col gap-2.5", role: "tabpanel", "data-role": "kho-du-lieu",
            {children}
            if one.is_none() || group.read_only() {
                p { class: NOTE, {group.about()} }
            }
            if group == Group::Prices || (one.is_none() && group.not_read_yet()) {
                p { class: "text-xs font-semibold text-[var(--warn)]", {t("kho.not_read")} }
            }
            if tables.len() > 1 {
                div { class: "flex shrink-0 flex-wrap gap-1", role: "group", "aria-label": t("kho.tables"),
                    for b in tables.clone() {
                        button {
                            key: "{b.ten}",
                            class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                            r#type: "button",
                            "aria-pressed": (now.as_ref().is_some_and(|n| n.ten == b.ten)).to_string(),
                            onclick: {
                                let ten = b.ten.clone();
                                move |_| choose(ten.clone())
                            },
                            "{b.nhan} ({b.so_dong})"
                        }
                    }
                }
            }
            if let Some(b) = now.clone() {
                if !b.ghi_chu.is_empty() {
                    p { class: NOTE, {b.ghi_chu.clone()} }
                }
                div { class: "flex flex-wrap items-center gap-2",
                    if as_grid() {
                        Kinds { all: all_kinds, kind: kind_now.clone(), on_pick: move |k| kind.set(k) }
                    } else {
                    input {
                        class: format!("{BOX} [@container(min-width:860px)]:w-[260px]"),
                        r#type: "search",
                        "data-role": "kho-tim",
                        "aria-label": t("kho.table_find"),
                        placeholder: t("kho.table_find"),
                        value: box_text(),
                        oninput: move |e| box_text.set(e.value()),
                    }
                    }
                    if !as_grid() && (one.is_none() || waiting() || b.so_can_xac_nhan > 0) {
                    button {
                        class: format!("{BTN} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                        r#type: "button",
                        "data-role": "kho-can-xac-nhan",
                        "aria-pressed": waiting().to_string(),
                        onclick: move |_| {
                            waiting.set(!waiting());
                            from.set(0);
                        },
                        {t("kho.need_check")} " ({b.so_can_xac_nhan})"
                    }
                    }
                    if one.as_deref() == Some(GRID) {
                        button { class: format!("{BTN} [@container(min-width:860px)]:ml-auto"), r#type: "button", "data-role": "kho-luoi-bang", onclick: move |_| {
                            open.set(None);
                            as_grid.set(!as_grid());
                        }, {t(if as_grid() { "kho.as_table" } else { "kho.as_grid" })} }
                    }
                    if group != Group::Seen {
                        button { class: if one.as_deref() == Some(GRID) { BTN.to_owned() } else { format!("{BTN} [@container(min-width:860px)]:ml-auto") }, r#type: "button", onclick: move |_| show.call(Side::Log(None)), {t("kho.table_history")} }
                    }
                    if !group.read_only() {
                        button { class: MAIN, r#type: "button", "data-role": "kho-them", onclick: move |_| show.call(Side::Row(None)), {t("kho.row_add")} }
                    }
                }
            }
            div {
                id: "kho-khung",
                class: "min-h-0 flex-1 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                tabindex: "0",
                "aria-label": t("kho.list"),
                "aria-busy": (!talk.settled).to_string(),
                if (talk.lost)() {
                    Note { words: t("kho.ask_failed"), on_retry: talk.again }
                } else if let Some(cells) = cells.clone() {
                    if cells.is_empty() {
                        Note { words: t("kho.rows_none") }
                    } else {
                        BendGrid {
                            rows: cells,
                            kind: kind_now,
                            picked: match &*open.read() { Some(Side::Row(Some(row))) => Some(key_of(row)), _ => None },
                            on_open: move |row| show.call(Side::Row(Some(row))),
                        }
                    }
                } else if let (Some(b), Some(r)) = (now.clone(), rows.clone()) {
                    if r.dong.is_empty() {
                        Note { words: if filtered || from() > 0 || r.chua_co.is_empty() {
                            t(if filtered { "kho.rows_no_match" } else if from() > 0 { "kho.page_gone" } else if group == Group::Seen { "kho.list_none" } else { "kho.rows_none" }).to_owned()
                        } else {
                            r.chua_co.clone()
                        } }
                    } else {
                        DataTable {
                            columns: b.wide(),
                            table: b.ten.clone(),
                            rows: r.dong,
                            picked: match &*open.read() { Some(Side::Row(Some(row))) => Some(key_of(row)), _ => None },
                            on_open: move |row| show.call(Side::Row(Some(row))),
                        }
                    }
                } else if asked && now.is_none() && talk.settled {
                    Note { words: t("kho.tables_none") }
                } else if talk.settled {
                    Note { words: t("kho.ask_failed"), on_retry: talk.again }
                } else {
                    Note { words: t("plugintab.loading"), loading: true }
                }
            }
            if as_grid() {
                p { class: format!("shrink-0 {NOTE}"), {t("kho.grid_note")} }
            }
            if let Some(words) = now.as_ref().and_then(not_counted) {
                p { class: format!("shrink-0 {NOTE}"), {words} }
            }
            if let Some(r) = &rows {
                Pager { from: from(), shown: r.dong.len(), total: r.tong, turn: move |to| from.set(to) }
            }
            if let Some(why) = (talk.refused)().filter(|_| open.read().is_none()) {
                p { class: "shrink-0 text-[var(--err)]", role: "alert", {why} }
            }
        }
        if let (Some(b), Some(what)) = (now.clone(), open()) {
            match what {
                Side::Row(Some(row)) if group.read_only() => rsx! {
                    Panel {
                        title: row_title(&b, &row),
                        refused: (talk.refused)(),
                        close,
                        foot: rsx! {
                            if let (Group::Seen, Some(f)) = (group, on_record) {
                                button { class: BTN, r#type: "button", "data-role": "kho-mo-ho-so", onclick: {
                                    let ma = row.get("ma_id").map(text).unwrap_or_default();
                                    move |_| f.call(ma.clone())
                                }, {t("kho.open_record")} }
                            } else if group == Group::Defs {
                                button { class: BTN, r#type: "button", onclick: {
                                    let id = row.get("id").cloned();
                                    move |_| show.call(Side::Log(id.clone()))
                                }, {t("kho.history")} }
                            }
                        },
                        IdButton { ma: row.get("ma_id").map(text).unwrap_or_default() }
                        {facts_of(columns_of(&b, &row))}
                    }
                },
                Side::Row(row) => rsx! {
                    RowPanel {
                        key: "{b.ten}-{row:?}",
                        table: b,
                        row,
                        refused: (talk.refused)(),
                        disabled,
                        act: talk.act,
                        close,
                        show,
                    }
                },
                Side::Log(_) => rsx! {
                    LogPanel {
                        columns: b.cot.clone(),
                        log: answer::<Log>(&talk.data.read(), "lich-su"),
                        refused: (talk.refused)(),
                        disabled,
                        display,
                        act: talk.act,
                        close,
                    }
                },
                Side::Die(ten) => rsx! {
                    Panel {
                        title: format!("{} {ten}", t("kho.die_numbers")),
                        wide: true,
                        refused: (talk.refused)(),
                        close,
                        foot: rsx! { button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.back")} } },
                        {bend_groups(answer::<Bends>(&talk.data.read(), "be"), talk.settled)}
                    }
                },
                Side::Related(ten) => rsx! {
                    RelatedPanel {
                        ten,
                        related: answer::<Related>(&talk.data.read(), "cong-doan"),
                        refused: (talk.refused)(),
                        close,
                    }
                },
            }
        }
        {toast(talk, disabled)}
    }
}

#[component]
fn DataTable(
    columns: Vec<Column>,
    /// The table they are of, for what an empty cell means there.
    #[props(default)]
    table: String,
    rows: Vec<Row>,
    picked: Option<String>,
    on_open: EventHandler<Row>,
) -> Element {
    // Only the first columns stay in a narrow area; the panel shows them all.
    let hide = |i: usize| if i > 2 { MINOR } else { "" };
    let side = |c: &Column| {
        if c.kieu == "so" {
            "text-right"
        } else {
            "text-left"
        }
    };
    rsx! {
        table { class: "w-full border-collapse", "data-role": "kho-bang",
            thead {
                tr {
                    for (i, c) in columns.iter().enumerate() {
                        th {
                            class: format!("sticky top-0 whitespace-nowrap bg-[var(--surface)] px-3 py-2 text-xs font-semibold text-[var(--text-muted)] shadow-[inset_0_-1px_0_var(--border-c)] {} {}", side(c), hide(i)),
                            scope: "col",
                            {c.nhan.clone()}
                        }
                    }
                }
            }
            tbody {
                for row in rows {
                    tr {
                        key: "{key_of(&row)}",
                        class: if picked.as_ref() == Some(&key_of(&row)) { "cursor-pointer bg-[var(--hover-bg)]" } else { "cursor-pointer hover:bg-[var(--hover-bg)]" },
                        "data-k": key_of(&row),
                        onclick: {
                            let row = row.clone();
                            move |_| on_open.call(row.clone())
                        },
                        for (i, c) in columns.iter().enumerate() {
                            td { class: format!("border-t border-[var(--border-c)] px-3 py-1.5 align-middle {} {}", side(c), hide(i)),
                                if i == 0 {
                                    button { class: "py-0.5 text-left font-semibold hover:underline", r#type: "button",
                                        {Some(row.get(&c.ten).map(text).unwrap_or_default()).filter(|s| !s.is_empty()).unwrap_or_else(|| t("kho.blank").to_owned())}
                                    }
                                    if !waiting_why(&row).is_empty() {
                                        span { class: "ml-2 inline-block whitespace-nowrap rounded-md border border-[var(--warn)] px-2 text-xs text-[var(--warn)]", title: waiting_why(&row), {t("kho.need_check")} }
                                    }
                                } else {
                                    {cell(&table, &c.ten, &row)}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What a box starts with for this value.
fn boxed(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// The fields the boxes changed, or the column whose number cannot be read.
fn changes(columns: &[Column], before: &Row, boxes: &[String]) -> Result<Row, String> {
    let mut after = Row::new();
    for (c, now) in columns.iter().zip(boxes) {
        if now.trim() == boxed(before.get(&c.ten)).trim() {
            continue;
        }
        let v = typed(&c.kieu, now).ok_or_else(|| c.ten.clone())?;
        after.insert(c.ten.clone(), v);
    }
    Ok(after)
}

/// The first text box among those the store says a refusal is about.
fn refused_column(columns: &[Column], named: &[String]) -> Option<String> {
    let mut all = columns.iter().filter(|c| c.kieu != "co");
    all.find(|c| named.contains(&c.ten)).map(|c| c.ten.clone())
}

/// A bend or price row has no name of its own: its first values name it.
pub(crate) fn row_title(table: &Table, row: &Row) -> String {
    (table.cot.iter().take(3))
        .filter_map(|c| row.get(&c.ten).map(text).filter(|s| !s.is_empty()))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Label and value of the columns of a row that hold something.
pub(crate) fn columns_of(table: &Table, row: &Row) -> Vec<(String, String)> {
    (table.cot.iter())
        .map(|c| {
            (
                c.nhan.clone(),
                row.get(&c.ten).map(text).unwrap_or_default(),
            )
        })
        .collect()
}

/// The fields of a record that hold something, label and value.
pub(crate) fn facts_of(all: Vec<(String, String)>) -> Element {
    rsx! {
        dl { class: "kt-dl",
            for (label, value) in all.into_iter().filter(|f| !f.1.is_empty()) {
                dt { {label} }
                dd { {value} }
            }
        }
    }
}

#[component]
pub(crate) fn RowPanel(
    table: Table,
    row: Option<Row>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<(&'static str, Value)>,
    close: Callback<()>,
    show: Callback<Side>,
    /// The record already shows what hangs on this row.
    #[props(default)]
    bare: bool,
) -> Element {
    let new = row.is_none();
    let old = row.clone().unwrap_or_default();
    let id = old.get("id").cloned().unwrap_or_default();
    let why = waiting_why(&old);
    // The columns do not change under an open panel: it is keyed by its table and row.
    let boxes: Vec<Signal<String>> = use_hook(|| {
        (table.cot.iter())
            .map(|c| Signal::new(boxed(old.get(&c.ten))))
            .collect()
    });
    let material = use_signal(String::new);
    let firm = use_signal(String::new);
    let wrong: Signal<Wrong> = use_signal(|| None);
    let ask = use_ask();
    let proof = use_proof("kho-bc", &table.ten);
    let all = refused;
    let refused = proof.left(all.clone());
    let named = try_use_context::<Desk>().zip(refused.as_ref());
    let at = named.and_then(|(d, why)| refused_column(&table.cot, &d.boxes(why)));
    let save = {
        let (table, old, boxes, id) = (table.clone(), old.clone(), boxes.clone(), id.clone());
        use_callback(move |()| {
            ask.nothing(false);
            let now: Vec<String> = boxes.iter().map(|b| b.peek().clone()).collect();
            let after = match changes(&table.cot, &old, &now) {
                Ok(a) => a,
                Err(col) => return say(wrong, format!("kho-c-{col}"), t("kho.bad_number")),
            };
            if after.is_empty() {
                return ask.nothing(true);
            }
            if new {
                let mut args = json!({ "hanh_dong": "them", "bang": table.ten, "dong": after });
                if proof.put(&mut args) {
                    act.call((DATA, args));
                }
                return;
            }
            let list = differences(&table.cot, &old, &after);
            let mut args = table.change(&id, &old, after);
            if !proof.put(&mut args) {
                return;
            }
            if table.asks_first() || proof.on {
                ask.edit(list, (DATA, args, None));
            } else {
                act.call((DATA, args));
            }
        })
    };
    let remove = {
        let (bang, id) = (table.ten.clone(), id.clone());
        move |_| {
            let args = json!({ "hanh_dong": "bo", "bang": bang, "id": id });
            ask.first(t("kho.sure_remove"), vec![], (DATA, args, None));
        }
    };
    let sent = use_callback(move |(tool, args, _): Act| act.call((tool, args)));
    let confirm = {
        let (bang, id) = (table.ten.clone(), id.clone());
        move |_| {
            let mut args = json!({ "hanh_dong": "xac-nhan", "bang": bang, "id": id });
            for (key, s) in [("vat_lieu", material), ("cong_ty", firm)] {
                let s = s.peek().trim().to_owned();
                if !s.is_empty() {
                    args[key] = s.into();
                }
            }
            if proof.put(&mut args) {
                act.call((DATA, args));
            }
        }
    };
    let has = |k: &str| table.cot.iter().any(|c| c.ten == k);
    let die = (table.ten == "khuon" && !bare)
        .then(|| old.get("ten").map(text).unwrap_or_default())
        .filter(|s| !s.is_empty());
    let related = (table.ten == "cong_doan" && !bare)
        .then(|| old.get("ten").map(text).unwrap_or_default())
        .filter(|s| !s.is_empty());
    let first_aside = (table.cot.iter())
        .find(|c| !table.is_counted(&c.ten))
        .map(|c| c.ten.clone());
    let title = if new {
        t("kho.row_add").to_owned()
    } else {
        row_title(&table, &old)
    };
    rsx! {
        Panel {
            title,
            refused: refused.clone().filter(|_| at.is_none()),
            close,
            foot: rsx! {
                if !new {
                    button { class: format!("mr-auto {BTN}"), r#type: "button", "data-role": "kho-bo", disabled, onclick: remove, {t("kho.remove")} }
                    button { class: BTN, r#type: "button", onclick: {
                        let id = id.clone();
                        move |_| show.call(Side::Log(Some(id.clone())))
                    }, {t("kho.history")} }
                }
                button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled: disabled || ask.is_open(), onclick: move |_| save.call(()), {t("kho.save")} }
            },
            IdButton { ma: old.get("ma_id").map(text).unwrap_or_default() }
            if !why.is_empty() {
                div { class: format!("flex flex-col gap-2 {CARD}"),
                    p { class: "text-[var(--warn)]", {t("kho.need_check")} ": {why}" }
                    if has("vat_lieu") {
                        Field { id: "kho-xn-vl", label: t("kho.right_material"), value: material, wrong, list: MATERIALS }
                    }
                    if has("cong_ty") {
                        Field { id: "kho-xn-ct", label: t("kho.right_company"), value: firm, wrong, list: COMPANIES }
                    }
                    button { class: format!("self-start {SMALL}"), r#type: "button", "data-role": "kho-xac-nhan", disabled, onclick: confirm, {t("kho.confirm")} }
                }
            }
            if let Some(name) = die {
                button { class: format!("self-start {BTN}"), r#type: "button", "data-role": "kho-so-be", onclick: move |_| show.call(Side::Die(name.clone())), {t("kho.die_numbers")} }
            }
            if let Some(name) = related {
                button { class: format!("self-start {BTN}"), r#type: "button", "data-role": "kho-lien-quan", onclick: move |_| show.call(Side::Related(name.clone())), {t("kho.related")} }
            }
            for (c, value) in table.cot.iter().zip(boxes.clone()).filter(|c| table.is_counted(&c.0.ten)).chain(table.cot.iter().zip(boxes.clone()).filter(|c| !table.is_counted(&c.0.ten))) {
                if first_aside.as_ref() == Some(&c.ten) {
                    h3 { key: "{c.ten}-", class: LABEL, {t("kho.not_counted")} }
                }
                if c.kieu == "co" {
                    Choice {
                        key: "{c.ten}",
                        id: format!("kho-c-{}", c.ten),
                        label: c.nhan.clone(),
                        value,
                        options: vec![(String::new(), t("kho.not_yet").to_owned()), ("true".into(), t("kho.yes").to_owned()), ("false".into(), t("kho.no").to_owned())],
                    }
                } else {
                    Field {
                        key: "{c.ten}",
                        id: format!("kho-c-{}", c.ten),
                        label: c.nhan.clone(),
                        value,
                        wrong,
                        decimal: c.kieu == "so",
                        refused: refused.clone().filter(|_| at.as_ref() == Some(&c.ten)),
                        on_enter: save,
                    }
                }
            }
            ProofBox { proof, refused: all, on_enter: save }
            AskBox { ask, disabled, act: sent }
        }
    }
}

/// `Nhãn: cũ thành mới`, one line for each field.
#[component]
pub(crate) fn Changes(list: Vec<Diff>) -> Element {
    let or_none = |s: String| {
        if s.is_empty() {
            t("kho.not_yet").to_owned()
        } else {
            s
        }
    };
    rsx! {
        ul { class: "flex flex-col gap-0.5 break-words",
            for (label, old, new) in list {
                li { key: "{label}", "{label}: " b { {or_none(old)} } " " {t("kho.becomes")} " " b { {or_none(new)} } }
            }
        }
    }
}

/// UTC text of the store in the person's own clock. A time without a zone (the chat of an order) is
/// office time already, so only its form changes. Anything else stays as written.
pub(crate) fn when(s: &str, display: &Display) -> String {
    let (at, display) = match chrono::DateTime::parse_from_rfc3339(s) {
        Ok(t) => (Some(t.timestamp_millis()), *display),
        Err(_) => (
            (s.parse::<chrono::NaiveDateTime>().ok()).map(|t| t.and_utc().timestamp_millis()),
            Display {
                offset_min: 0,
                ..*display
            },
        ),
    };
    at.and_then(|ms| u64::try_from(ms).ok())
        .map_or_else(|| s.to_owned(), |ms| fmt_datetime(ms, &display))
}

#[component]
pub(crate) fn LogPanel(
    columns: Vec<Column>,
    log: Option<Log>,
    refused: Option<String>,
    disabled: bool,
    display: Display,
    act: Callback<(&'static str, Value)>,
    close: Callback<()>,
) -> Element {
    rsx! {
        Panel {
            title: t("kho.history").to_owned(),
            refused,
            close,
            foot: rsx! { button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.back")} } },
            match log {
                None => rsx! { p { class: NOTE, role: "status", {t("plugintab.loading")} } },
                Some(l) if l.lich_su.is_empty() => rsx! { p { class: NOTE, {t("kho.log_none")} } },
                Some(l) => rsx! {
                    for (i, e) in l.lich_su.into_iter().enumerate() {
                        div { key: "{i}-{e.id}", class: format!("flex flex-col gap-1 {CARD}"),
                            p { class: "break-words", {sentence(&e.viec)} }
                            p { class: NOTE, "{when(&e.luc, &display)} · {e.may}" }
                            if e.theo_ten {
                                p { class: "text-xs text-[var(--warn)]", {t("kho.by_name")} }
                            }
                            {trace(&e.vet)}
                            if !e.truoc.is_empty() && !e.sau.is_empty() {
                                Changes { list: differences(&columns, &e.truoc, &e.sau) }
                            }
                            if e.hoan_tac {
                                button {
                                    class: format!("self-start {SMALL}"),
                                    r#type: "button",
                                    disabled,
                                    onclick: {
                                        let su = e.id.clone();
                                        move |_| act.call((DATA, json!({ "hanh_dong": "hoan-tac", "su": su })))
                                    },
                                    {t("kho.undo")}
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

/// The groups of bend numbers, one table each; the store sends no empty group.
fn bend_groups(bends: Option<Bends>, settled: bool) -> Element {
    let Some(b) = bends.filter(|_| settled) else {
        return rsx! { p { class: NOTE, role: "status", {t(if settled { "kho.ask_failed" } else { "plugintab.loading" })} } };
    };
    rsx! {
        if !b.loai_be.is_empty() {
            p { class: NOTE, {t("kho.bend_kind")} " " {b.loai_be.join(", ")} }
        }
        if b.nhom.is_empty() {
            p { class: NOTE, {t("kho.bend_none")} }
        }
        for g in b.nhom {
            section { key: "{g.bang}-{g.nhan}", class: "flex min-w-0 flex-col gap-1",
                h3 { class: LABEL, {g.nhan.clone()} }
                div { class: "overflow-x-auto",
                    table { class: "w-full border-collapse text-xs",
                        thead {
                            tr {
                                for c in g.cot.clone() {
                                    th { key: "{c.ten}", class: "whitespace-nowrap px-2 py-1 text-left font-semibold text-[var(--text-muted)]", scope: "col", {c.nhan} }
                                }
                            }
                        }
                        tbody {
                            for (i, row) in g.dong.iter().enumerate() {
                                tr { key: "{i}",
                                    for c in g.cot.iter() {
                                        td { key: "{c.ten}", class: "border-t border-[var(--border-c)] px-2 py-1 tabular-nums", {row.get(&c.ten).map(text).unwrap_or_default()} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The arguments of the bend numbers of a material at one thickness.
fn bend_args(material: &str, thick: &str) -> Option<Value> {
    let mm = typed("so", thick).filter(|v| !v.is_null())?;
    Some(json!({ "hanh_dong": "be", "vat_lieu": material, "do_day": mm }))
}

/// "Số bẻ" in the panel of a material: choose a thickness, then see the groups.
#[component]
pub(crate) fn BendNumbers(
    material: String,
    /// Thicknesses in mm, with a space between.
    thick: String,
    kho: Kho,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
) -> Element {
    let mut chosen = use_signal(String::new);
    let wanted = bend_args(&material, &chosen.read())
        .map(|a| vec![query("be", DATA, a)])
        .unwrap_or_default();
    let made = use_callback(|()| {});
    let talk = use_talk(wanted, Some(&kho), rev, disabled, run, made);
    rsx! {
        section { class: "flex min-w-0 flex-col gap-1.5", "data-role": "kho-so-be",
            h3 { class: LABEL, {t("kho.bend_numbers")} }
            if thick.split_whitespace().next().is_none() {
                p { class: NOTE, {t("kho.bend_no_thick")} }
            } else {
                select {
                    class: BOX,
                    "aria-label": t("kho.bend_thick"),
                    onchange: move |e| chosen.set(e.value()),
                    option { value: "", selected: chosen.read().is_empty(), {t("kho.bend_thick")} }
                    for d in thick.split_whitespace().map(str::to_owned) {
                        option { key: "{d}", value: d.clone(), selected: *chosen.read() == d, "{d} mm" }
                    }
                }
            }
            if let Some(why) = (talk.refused)() {
                p { class: "text-[var(--err)]", role: "alert", {why} }
            }
            if (talk.lost)() {
                Note { words: t("kho.ask_failed"), on_retry: talk.again }
            } else if !chosen.read().is_empty() {
                {bend_groups(answer::<Bends>(&talk.data.read(), "be"), talk.settled)}
            }
        }
    }
}

/// A titled list of one-line entries, with what to say when it is empty.
fn part(title: &'static str, none: &'static str, lines: Vec<String>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-1",
            h3 { class: LABEL, {title} }
            if lines.is_empty() {
                p { class: NOTE, {none} }
            }
            ul {
                for (i, line) in lines.into_iter().enumerate() {
                    li { key: "{i}", class: "break-words border-t border-[var(--border-c)] py-1 first:border-t-0", {line} }
                }
            }
        }
    }
}

#[component]
fn RelatedPanel(
    ten: String,
    related: Option<Related>,
    refused: Option<String>,
    close: Callback<()>,
) -> Element {
    rsx! {
        Panel {
            title: ten,
            refused,
            close,
            foot: rsx! { button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.back")} } },
            match related {
                None => rsx! { p { class: NOTE, role: "status", {t("plugintab.loading")} } },
                Some(r) => rsx! {
                    {part(t("kho.rel_rules"), t("kho.rel_rules_none"), r.quy_chuan.iter().map(summary).collect())}
                    {part(t("kho.rel_prices"), t("kho.rel_prices_none"), r.gia.iter().flat_map(|p| p.lines()).collect())}
                    {part(t("kho.rel_limits"), t("kho.rel_limits_none"), r.gioi_han.iter().map(summary).collect())}
                    {part(t("kho.rel_plates"), t("kho.rel_plates_none"), r.tam.iter().map(summary).collect())}
                    if r.so_tam > r.tam.len() as u64 {
                        p { class: NOTE, "{r.so_tam} " {t("kho.rel_total")} }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use ahw_core::format::DateFormat;

    fn table(ten: &str, muc: &str) -> Table {
        serde_json::from_value(json!({
            "ten": ten, "nhan": "Bảng thử", "muc": muc, "so_dong": 1, "so_can_xac_nhan": 1,
            "cot": [{ "ten": "ten", "nhan": "Tên", "kieu": "chu" }, { "ten": "gia", "nhan": "Giá", "kieu": "so" }, { "ten": "co", "nhan": "Còn dùng", "kieu": "co" }]
        }))
        .unwrap()
    }

    fn row() -> Row {
        let v = json!({ "id": 4, "can_xac_nhan": "chưa nối vật liệu", "ten": "Dòng thử", "gia": 12.5, "co": null });
        v.as_object().unwrap().clone()
    }

    /// KN 32: a row is opened on its own page, counted among the rows its branch shows.
    #[test]
    fn kn_32_a_row_is_found_on_its_page_by_its_id() {
        let all: Vec<Row> = (0..120)
            .map(|i| {
                let kind = if i % 2 == 0 { json!("V") } else { Value::Null };
                let r = json!({ "id": i, "ma_id": format!("D-KN-{i:04}"), "kieu": kind });
                r.as_object().unwrap().clone()
            })
            .collect();
        let at = |only: Option<Value>, ma: &str| {
            stands_at(&all, only.as_ref(), ma).map(|(page, r)| (page, text(&r["id"])))
        };
        assert_eq!(at(None, "D-KN-0103"), Some((100, "103".into())));
        assert_eq!(at(None, "D-KN-0049"), Some((0, "49".into())));
        let round = Some(json!({ "kieu": "V" }));
        assert_eq!(at(round.clone(), "D-KN-0102"), Some((50, "102".into())));
        assert_eq!(at(round, "D-KN-0103"), None);
        let none = Some(json!({ "kieu": null }));
        assert_eq!(at(none, "D-KN-0103"), Some((50, "103".into())));
    }

    #[test]
    fn only_changed_boxes_are_sent_and_numbers_are_read() {
        let (t, old) = (table("gia_thu", "gia"), row());
        let same = ["Dòng thử".to_owned(), "12.5".into(), "".into()];
        assert!(changes(&t.cot, &old, &same).unwrap().is_empty());
        let new = ["Dòng thử".to_owned(), "13,5".into(), "true".into()];
        let after = changes(&t.cot, &old, &new).unwrap();
        assert_eq!(Value::Object(after), json!({ "gia": 13.5, "co": true }));
        let bad = ["Dòng thử".to_owned(), "mười".into(), "".into()];
        assert_eq!(changes(&t.cot, &old, &bad), Err("gia".into()));
    }

    #[component]
    fn Sheet() -> Element {
        let act = use_callback(|_: (&'static str, Value)| {});
        let close = use_callback(|()| {});
        let show = use_callback(|_: Side| {});
        rsx! {
            RowPanel { table: table("cong_doan", "gia_cong"), row: Some(row()), refused: None, disabled: false, act, close, show }
            DataTable { columns: table("cong_doan", "gia_cong").cot, rows: vec![row()], picked: None, on_open: |_| {} }
            LogPanel {
                columns: table("x", "gia").cot,
                log: serde_json::from_value::<Log>(json!({ "lich_su": [{ "id": 9, "luc": "2026-01-02T08:00:00Z", "may": "may-01", "viec": "sửa giá", "truoc": { "gia": 1 }, "sau": { "gia": 2 }, "hoan_tac": true }] })).unwrap(),
                refused: None, disabled: false,
                display: Display { offset_min: 0, date: DateFormat::Dmy },
                act, close,
            }
        }
    }

    #[test]
    fn a_time_is_shown_on_the_office_clock_whatever_its_form() {
        let vn = Display {
            offset_min: 420,
            date: DateFormat::Dmy,
        };
        for (from, shown) in [
            ("2026-01-02T08:00:00Z", "02/01/2026 15:00:00"),
            ("2026-01-02T08:00:00.041", "02/01/2026 08:00:00"),
            ("hôm qua", "hôm qua"),
        ] {
            assert_eq!(when(from, &vn), shown);
        }
    }

    #[test]
    fn a_row_its_table_and_its_history_show_and_name_their_controls() {
        let mut dom = VirtualDom::new(Sheet);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in [
            "chưa nối vật liệu",
            "kho-xac-nhan",
            "kho-lien-quan",
            "Còn dùng",
            "02/01/2026 08:00:00",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains("kho-chac"), "{h}");
        assert_controls_named(&h);
    }

    #[component]
    fn Whole(group: Group) -> Element {
        rsx! { KhoData { group, kho: Some(Kho::default()), rev: 0, disabled: false, display: Display { offset_min: 0, date: DateFormat::Dmy }, run: |_| {} } }
    }

    #[test]
    fn prices_and_work_say_nothing_else_reads_them_yet() {
        for (group, said) in [
            (Group::Work, true),
            (Group::Prices, true),
            (Group::Terms, false),
        ] {
            let mut dom = VirtualDom::new_with_props(Whole, WholeProps { group });
            dom.rebuild_in_place();
            let h = dioxus_ssr::render(&dom);
            assert_eq!(h.contains(t("kho.not_read")), said, "{h}");
            assert!(h.contains(t("plugintab.loading")), "{h}");
            assert_controls_named(&h);
        }
    }

    #[test]
    fn bend_numbers_are_asked_for_one_thickness_and_shown_by_group() {
        assert_eq!(bend_args("SUS304 2B", ""), None);
        let want = json!({ "hanh_dong": "be", "vat_lieu": "SUS304 2B", "do_day": 1.5 });
        assert_eq!(bend_args("SUS304 2B", "1.5"), Some(want));
        #[component]
        fn Groups() -> Element {
            let b = serde_json::from_value(
                json!({ "loai_be": ["SUS"], "nhom": [{ "bang": "be_90", "nhan": "Bẻ 90°", "cot": [{ "ten": "k", "nhan": "Khuôn", "kieu": "chu" }], "dong": [{ "k": "V9" }] }] }),
            );
            bend_groups(b.ok(), true)
        }
        let mut dom = VirtualDom::new(Groups);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in ["SUS", "Bẻ 90°", "Khuôn", "V9"] {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    #[test]
    fn a_kept_answer_is_not_asked_again() {
        let q = |n: &str| query(n, DATA, Value::Null);
        let (one, two) = (vec![q("a")], vec![q("a"), q("b")]);
        assert_eq!(unasked(&two, None, true), two);
        assert_eq!(unasked(&two, Some(&one), true), [q("b")]);
        assert!(unasked(&one, Some(&two), true).is_empty());
        // Without keeping, other queries are asked whole.
        assert_eq!(unasked(&two, Some(&one), false), two);
        assert!(unasked(&two, Some(&two), false).is_empty());
    }

    #[test]
    fn kn_34_a_row_asks_for_evidence_and_its_history_says_who() {
        #[component]
        fn Kept() -> Element {
            crate::plugin_kho_bc::tests::desk("An");
            rsx! { Sheet {} }
        }
        let mut dom = VirtualDom::new(Kept);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in ["kho-bc-don", "Loại bằng chứng"] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert_controls_named(&h);
        // An older store has neither.
        let mut dom = VirtualDom::new(Sheet);
        dom.rebuild_in_place();
        assert!(!dioxus_ssr::render(&dom).contains("kho-bc-don"));
        #[component]
        fn Old() -> Element {
            let act = use_callback(|_: (&'static str, Value)| {});
            let close = use_callback(|()| {});
            let log = json!({ "lich_su": [{ "id": 9, "luc": "2026-01-02T08:00:00Z", "may": "may-01", "viec": "sửa", "ai_lam": "Chưa ghi" }] });
            rsx! { LogPanel { columns: vec![], log: serde_json::from_value::<Log>(log).unwrap(), refused: None, disabled: false, display: Display { offset_min: 0, date: DateFormat::Dmy }, act, close } }
        }
        let mut dom = VirtualDom::new(Old);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in ["Ai làm", "Thay mặt ai", "Lượt chạy", "Theo luật", "Dựa vào"] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert_eq!(h.matches("Chưa ghi").count(), 5, "{h}");
    }

    /// The store names the column: its box is marked, and nothing else.
    #[test]
    fn a_refused_value_stands_at_the_box_the_store_names() {
        let cols = table("x", "gia").cot;
        for (named, at) in [
            (vec!["gia"], Some("gia")),
            (vec!["gia", "ten"], Some("ten")),
            (vec!["bang_chung.ngay"], None),
            (vec![], None),
        ] {
            let named: Vec<String> = named.into_iter().map(str::to_owned).collect();
            let got = refused_column(&cols, &named);
            assert_eq!(got.as_deref(), at, "{named:?}");
        }
    }

    #[test]
    fn each_tab_takes_its_own_tables() {
        assert!(Group::Surfaces.holds(&table("be_mat", "vat_lieu")));
        assert!(!table("be_mat", "vat_lieu").asks_first());
        assert!(Group::Work.holds(&table("be_90", "gia_cong")));
        assert!(Group::Prices.holds(&table("gia_vat_lieu", "gia")));
        assert!(Group::Terms.holds(&table("thuat_ngu", "tri_thuc")));
        assert!(!Group::Cases.holds(&table("thuat_ngu", "tri_thuc")));
        assert!(Group::Cases.holds(&table("loi_don", "tri_thuc")));
    }
}
