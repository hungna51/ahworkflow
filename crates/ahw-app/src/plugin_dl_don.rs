//! G21: the orders, plates and chats of the data store.

use ahw_core::plugin_kho_dl::{
    Branch, Counts, LIST, PLATES, Plates as Found, ask, cell, got, mark, month_words, order_args,
    plate_args,
};
use ahw_core::plugin_kho_du::{Detail, Hits, ORDERS, Order, Orders as Listed, text};
use dioxus::prelude::*;
use serde_json::{Map, Value, json};

use crate::plugin_dl::{BLUE, GREEN, Part, To, WARN, branch, use_last};
use crate::plugin_dl_bang::all_tables;
use crate::plugin_kho::{BOX, BTN, LABEL, NOTE, SMALL, focus};
use crate::plugin_kho_bang::{Note, use_settled_text, when};
use crate::plugin_kho_don::{
    HEAD, OK_TAG, OrderView, PLAIN_TAG, TD, WARN_TAG, fault_tag, open_said, when_day,
};
use crate::plugin_kho_muc::thousands;
use crate::strings::t;

/// Messages asked for at a time.
const HITS: u64 = 80;

fn counts() -> Value {
    ask(ORDERS, json!({ "hanh_dong": "dem" }))
}

fn whole(id: &Value) -> Value {
    ask(ORDERS, json!({ "hanh_dong": "xem", "id": id }))
}

/// What the tab of the orders shows; it stays while another tab is open.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Orders {
    branch: Signal<Branch>,
    typed: Signal<String>,
    find: Signal<String>,
    /// How many times 60 orders are listed.
    pages: Signal<u64>,
    /// `None`: the first of the list.
    pick: Signal<Option<Value>>,
    pub part: Signal<usize>,
    as_table: Signal<bool>,
    /// The record covers the list on a narrow screen.
    cover: Signal<bool>,
    months: Signal<bool>,
    /// The year whose months are shown; empty: none, `None`: the last one.
    year: Signal<Option<String>>,
    firms: Signal<bool>,
    said: Signal<Option<String>>,
    /// The code of another order, while its id is being asked.
    origin: Signal<Option<String>>,
    /// Goes up when a message is opened, so that the record goes to it.
    visit: Signal<u32>,
}

impl Orders {
    pub fn hook() -> Orders {
        let state = Orders {
            branch: use_signal(Branch::default),
            typed: use_signal(String::new),
            find: use_signal(String::new),
            pages: use_signal(|| 1),
            pick: use_signal(|| None),
            part: use_signal(|| 0),
            as_table: use_signal(|| false),
            cover: use_signal(|| false),
            months: use_signal(|| true),
            year: use_signal(|| None),
            firms: use_signal(|| false),
            said: use_signal(|| None),
            origin: use_signal(|| None),
            visit: use_signal(|| 0),
        };
        let mut s = state;
        use_settled_text(
            s.typed,
            use_callback(move |now: String| {
                if *s.find.peek() != now {
                    s.find.set(now);
                    s.pages.set(1);
                    s.pick.set(None);
                }
            }),
        );
        state
    }

    fn page(self, n: u64) -> Value {
        ask(
            ORDERS,
            order_args(&self.branch.read(), &self.find.read(), n),
        )
    }

    /// The order whose record is shown.
    fn id(self, data: &Map<String, Value>) -> Option<Value> {
        (self.pick)().or_else(|| Some(got::<Listed>(data, &self.page(0))?.don.first()?.id.clone()))
    }

    pub fn wanted(self, data: &Map<String, Value>) -> Vec<Value> {
        let mut all: Vec<Value> = (0..(self.pages)()).map(|n| self.page(n)).collect();
        all.push(counts());
        all.extend(self.id(data).map(|id| whole(&id)));
        all.extend(self.lost_code());
        all
    }

    fn lost_code(self) -> Option<Value> {
        let code = (self.origin)()?;
        Some(ask(ORDERS, order_args(&Branch::All, &code, 0)))
    }

    /// The id and the code of the order on the screen.
    pub fn shown(self, data: &Map<String, Value>) -> Option<(Value, String)> {
        let id = self.id(data)?;
        let d = got::<Detail>(data, &whole(&id))?;
        Some((id, d.don.ma))
    }

    /// Opens one order, wherever it is in the list.
    pub fn show(&mut self, id: Value) {
        if self.pick.peek().as_ref() != Some(&id) {
            self.part.set(0);
        }
        self.branch.set(Branch::All);
        self.typed.set(String::new());
        self.find.set(String::new());
        self.as_table.set(false);
        self.said.set(None);
        self.pick.set(Some(id));
        self.cover.set(true);
        self.visit += 1;
    }

    fn go(&mut self, to: Branch) {
        self.branch.set(to);
        self.pages.set(1);
        self.pick.set(None);
        self.cover.set(false);
    }
}

fn state_tag(o: &Order) -> Element {
    rsx! {
        span { class: if o.da_chot { OK_TAG } else { PLAIN_TAG }, {t(if o.da_chot { "kho.locked" } else { "kho.not_locked" })} }
    }
}

#[component]
pub(crate) fn OrdersView(state: Orders, part: Part) -> Element {
    let mut state = state;
    let data = part.talk.data.read();
    let settled = part.talk.settled;
    let count = got::<Counts>(&data, &counts()).unwrap_or_default();
    let pages: Vec<Listed> = (0..(state.pages)())
        .map_while(|n| got(&data, &state.page(n)))
        .collect();
    let listed = (!pages.is_empty()).then(|| {
        let total = pages[0].tong;
        let all: Vec<Order> = pages.into_iter().flat_map(|p| p.don).collect();
        (total, all)
    });
    let fresh = listed.is_some();
    let listed = use_last(listed);
    let id = state.id(&data);
    let detail = (id.as_ref()).and_then(|id| got::<Detail>(&data, &whole(id)));
    let found = (state.lost_code()).and_then(|q| got::<Listed>(&data, &q));
    drop(data);
    use_effect(use_reactive!(|(found, settled)| {
        let (Some(code), Some(found), true) = (state.origin.peek().clone(), found, settled) else {
            return;
        };
        state.origin.set(None);
        match found.don.iter().find(|d| d.ma == code) {
            Some(d) => state.show(d.id.clone()),
            None => state.said.set(Some(t("kho.kin_gone").to_owned())),
        }
    }));
    let open = use_callback(move |id: Value| {
        state.said.set(None);
        state.pick.set(Some(id));
        state.as_table.set(false);
        state.cover.set(true);
    });
    let more = listed
        .as_ref()
        .filter(|_| fresh)
        .map_or(0, |l| l.0.saturating_sub(l.1.len() as u64).min(LIST));
    let total = listed.as_ref().map_or(0, |l| l.0);
    let empty = listed.as_ref().is_some_and(|l| l.1.is_empty());
    let table = (state.as_table)();
    let more_button = rsx! {
        if more > 0 {
            button { class: format!("{BTN} my-2 self-start"), r#type: "button", "data-role": "dl-them", onclick: move |_| state.pages += 1, {t("dl.more")} " {more} " {t("dl.orders_word")} }
        }
    };
    let head = rsx! {
        div { class: "flex shrink-0 flex-wrap items-center gap-2",
            button { class: BTN, r#type: "button", "data-role": "dl-dang", onclick: move |_| state.as_table.toggle(), {t(if table { "dl.as_list" } else { "dl.as_table" })} }
            span { class: "text-[var(--text-muted)]", role: "status", {thousands(total)} " " {t("dl.orders_word")} }
        }
    };
    if table {
        return rsx! {
            div { class: "kd-giua",
                {head}
                div { class: "kd-bang kd-cuon", id: "kho-khung", "aria-busy": (!settled).to_string(),
                    if let Some((_, all)) = listed.filter(|l| !l.1.is_empty()) {
                        table { class: "w-full border-collapse", "data-role": "dl-bang-don",
                            thead {
                                tr {
                                    for (name, right) in [("kho.c_order", false), ("kho.c_company", false), ("kho.c_done", false), ("kho.c_plate", true), ("kho.need_look", true), ("kho.c_messages", true), ("kho.c_state", false)] {
                                        th { class: if right { format!("{HEAD} kd-phai") } else { HEAD.to_owned() }, scope: "col", {t(name)} }
                                    }
                                }
                            }
                            tbody {
                                for o in all {
                                    tr {
                                        key: "{text(&o.id)}",
                                        class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                                        onclick: {
                                            let id = o.id.clone();
                                            move |_| open.call(id.clone())
                                        },
                                        td { class: TD, button { class: "kt-lien", r#type: "button", {o.ma.clone()} } {fault_tag(o.had_faults())} }
                                        td { class: TD, {o.khach.clone()} }
                                        td { class: TD, {day_or_blank(&o.ngay_hoan_thanh)} }
                                        td { class: format!("{TD} kd-phai"), "{o.so_tam}" }
                                        td { class: format!("{TD} kd-phai"), "{o.so_can_xem}" }
                                        td { class: format!("{TD} kd-phai"), "{o.so_tin}" }
                                        td { class: TD, {state_tag(&o)} }
                                    }
                                }
                            }
                        }
                    } else if empty {
                        p { class: "kd-trong", {t("dl.no_order")} }
                    } else {
                        Note { words: t("plugintab.loading"), loading: true }
                    }
                }
                {more_button}
            }
        };
    }
    let has_id = id.is_some();
    rsx! {
        div { class: "kt-b3",
            {tree(state, &count)}
            section { class: "kt-ds", "aria-label": t("kho.list"),
                input {
                    class: BOX,
                    r#type: "search",
                    "data-role": "dl-tim",
                    "aria-label": t("dl.orders_find"),
                    placeholder: t("dl.orders_find"),
                    value: (state.typed)(),
                    oninput: move |e| state.typed.set(e.value()),
                }
                {head}
                div { id: "kho-khung", class: "kd-cuon", tabindex: "-1", "aria-busy": (!settled).to_string(),
                    if let Some((_, all)) = listed.filter(|l| !l.1.is_empty()) {
                        for o in all {
                            button {
                                key: "{text(&o.id)}",
                                class: "kt-dong kd-don",
                                r#type: "button",
                                "data-k": text(&o.id),
                                "aria-current": (id.as_ref() == Some(&o.id)).then_some("true"),
                                onclick: {
                                    let id = o.id.clone();
                                    move |_| open.call(id.clone())
                                },
                                b { {o.ma.clone()} }
                                if o.had_faults() {
                                    i { class: WARN_TAG, "data-role": "kho-tung-loi", {t("kho.had_errors")} }
                                }
                                if o.so_can_xem > 0 {
                                    i { class: WARN_TAG, {t("kho.need_look")} }
                                }
                                span { class: "kt-so kd-cat", title: o.khach.clone(), {o.khach.clone()} }
                            }
                        }
                        {more_button}
                    } else if empty {
                        p { class: "kd-trong", {t("dl.no_order")} }
                    } else if !settled {
                        p { class: "kd-trong", role: "status", {t("plugintab.loading")} }
                    }
                }
            }
            article { class: if (state.cover)() { "kt-hs kt-mo" } else { "kt-hs" }, "aria-label": t("dl.record"),
                button {
                    class: format!("kt-ve {SMALL}"),
                    r#type: "button",
                    "data-role": "dl-ve",
                    onclick: move |_| {
                        state.cover.set(false);
                        focus("#kho-khung [aria-current=\"true\"]");
                    },
                    {t("dl.to_list")}
                }
                if let Some(d) = detail {
                    OrderView {
                        key: "{text(&d.don.id)}-{state.visit}",
                        detail: d,
                        disabled: part.disabled,
                        display: part.display,
                        act: part.talk.act,
                        on_origin: move |code| state.origin.set(Some(code)),
                        said: state.said,
                        quiet: true,
                        part: state.part,
                    }
                    {open_said(state.said)}
                } else if has_id && !settled {
                    Note { words: t("plugintab.loading"), loading: true }
                } else if has_id {
                    Note { words: t("kho.order_failed"), on_retry: part.talk.again }
                }
            }
        }
    }
}

fn day_or_blank(day: &str) -> Element {
    match when_day(day) {
        d if d.is_empty() => {
            rsx! { span { class: "text-[var(--text-muted)]", {t("dl.unwritten")} } }
        }
        d => rsx! { {d} },
    }
}

fn tree(mut state: Orders, count: &Counts) -> Element {
    let now = (state.branch)();
    let line = |color: &'static str, name: &str, to: Branch| {
        let on = now == to;
        let n = count.of(&to);
        let go = Callback::new(move |()| state.go(to.clone()));
        branch(color, name, Some(n), on, None, None, go)
    };
    let month = |m: &Option<String>| {
        let name = (m.as_deref()).map_or_else(|| t("kho.done_blank").to_owned(), month_words);
        line(GREEN, &name, Branch::Month(m.clone()))
    };
    let years = count.years();
    let months: Vec<Element> = if years.is_empty() {
        count.thang.iter().map(|m| month(&m.thang)).collect()
    } else {
        let open = (state.year)().unwrap_or_else(|| years[0].0.clone());
        let mut all: Vec<Element> = (years.into_iter())
            .map(|(y, n)| {
                let is_open = open == y;
                let inside: Vec<Element> = (count.thang.iter())
                    .filter(|m| is_open && m.thang.as_ref().is_some_and(|t| t.starts_with(&y)))
                    .map(|m| month(&m.thang))
                    .collect();
                let to = if is_open { String::new() } else { y.clone() };
                let fold = Callback::new(move |()| state.year.set(Some(to.clone())));
                rsx! {
                    {branch(GREEN, &y, Some(n), false, Some(is_open), None, fold)}
                    {twigs(inside)}
                }
            })
            .collect();
        all.extend((count.thang.iter().filter(|m| m.thang.is_none())).map(|m| month(&m.thang)));
        all
    };
    let dated = (count.thang.iter().filter(|m| m.thang.is_some()))
        .map(|m| m.so)
        .sum();
    let parent = match &now {
        Branch::Firm(Some(c)) | Branch::Sub(c, _) => Some(c.clone()),
        _ => None,
    };
    let firms: Vec<Element> = (count.cong_ty.iter().filter(|_| (state.firms)()))
        .map(|f| {
            let Some(name) = &f.ten else {
                return line(BLUE, t("dl.firm_blank"), Branch::Firm(None));
            };
            let subs: Vec<Element> = (f.con.iter())
                .filter(|_| parent.as_ref() == Some(name))
                .filter_map(|s| s.ten.as_ref())
                .map(|s| line(BLUE, s, Branch::Sub(name.clone(), s.clone())))
                .collect();
            rsx! {
                {line(BLUE, name, Branch::Firm(Some(name.clone())))}
                {twigs(subs)}
            }
        })
        .collect();
    let mut states = vec![
        line(WARN, t("dl.need_look"), Branch::Look),
        line(WARN, t("kho.not_locked"), Branch::Open),
    ];
    // An older store cannot list them alone.
    if count.tung_loi.is_some() {
        states.push(line(WARN, t("kho.had_errors"), Branch::Faulty));
    }
    let named = count.cong_ty.iter().filter(|f| f.ten.is_some()).count() as u64;
    let show_months = (state.months)();
    rsx! {
        nav { class: "kt-nav", "aria-label": t("dl.branches"), "data-role": "dl-cay",
            {line(GREEN, t("dl.all_orders"), Branch::All)}
            {twigs(states)}
            {branch(GREEN, t("dl.by_month"), Some(dated), false, Some(show_months), None, Callback::new(move |()| state.months.toggle()))}
            if show_months {
                {twigs(months)}
            }
            {branch(BLUE, t("dl.by_firm"), Some(named), false, Some((state.firms)()), None, Callback::new(move |()| state.firms.toggle()))}
            {twigs(firms)}
        }
    }
}

/// The lines under a branch.
fn twigs(all: Vec<Element>) -> Element {
    rsx! {
        if !all.is_empty() {
            div { class: "kt-cay",
                for one in all {
                    div { class: "kt-nhanh", {one} }
                }
            }
        }
    }
}

/// The search for plates.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Plates {
    /// Material, thickness from and to, company.
    typed: Signal<[String; 4]>,
    settled: Signal<[String; 4]>,
}

impl Plates {
    pub fn hook() -> Plates {
        let typed = use_signal(<[String; 4]>::default);
        let mut settled = use_signal(<[String; 4]>::default);
        let now = typed();
        use_effect(use_reactive!(|now| {
            spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                if *typed.peek() == now && *settled.peek() != now {
                    settled.set(now);
                }
            });
        }));
        Plates { typed, settled }
    }

    pub fn wanted(self) -> Vec<Value> {
        let [material, from, to, firm] = &*self.settled.read();
        (plate_args(material, from, to, firm).into_iter())
            .map(|a| ask(ORDERS, a))
            .collect()
    }
}

#[component]
pub(crate) fn PlatesView(state: Plates, part: Part) -> Element {
    let mut typed = state.typed;
    let wanted = state.wanted();
    let wrong = wanted.is_empty();
    let found = use_last((wanted.first()).and_then(|q| got::<Found>(&part.talk.data.read(), q)));
    let fields = [
        ("kho.c_material", "190px", ""),
        ("dl.t_from", "84px", ""),
        ("dl.t_to", "84px", ""),
        ("kho.c_customer", "190px", "kho.part_of_name"),
    ];
    rsx! {
        div { class: "kd-giua",
            p { class: "text-[var(--text-muted)]", {t("dl.plates_about")} }
            div { class: "flex shrink-0 flex-wrap items-end gap-2",
                for (i, (name, width, hint)) in fields.into_iter().enumerate() {
                    label { class: "grid gap-1", style: "width: {width}; max-width: 100%",
                        span { class: LABEL, {t(name)} }
                        input {
                            class: BOX,
                            "data-role": "dl-tam-{i}",
                            inputmode: if hint.is_empty() && i > 0 { "decimal" },
                            "aria-invalid": (wrong && (i == 1 || i == 2)).to_string(),
                            placeholder: if hint.is_empty() { "" } else { t(hint) },
                            value: typed.read()[i].clone(),
                            oninput: move |e| typed.write()[i] = e.value(),
                        }
                    }
                }
                span { class: "py-1.5 text-[var(--text-muted)]", role: "status",
                    if wrong {
                        {t("dl.not_a_number")}
                    } else if let Some(f) = &found {
                        {thousands(f.tong)} " " {t("kho.plate_count")}
                        if f.tong > PLATES {
                            {t("dl.plates_cut")}
                        }
                    }
                }
            }
            div { class: "kd-bang kd-cuon", "aria-busy": (!part.talk.settled).to_string(),
                table { class: "w-full border-collapse", "data-role": "dl-bang-tam",
                    thead {
                        tr {
                            for (name, right) in [("kho.c_order", false), ("kho.c_plate", false), ("kho.c_material", false), ("kho.c_t", true), ("kho.c_qty", true), ("kho.c_flat", false), ("kho.c_customer", false)] {
                                th { class: if right { format!("{HEAD} kd-phai") } else { HEAD.to_owned() }, scope: "col", {t(name)} }
                            }
                        }
                    }
                    tbody {
                        if found.as_ref().is_some_and(|f| f.tam.is_empty()) {
                            tr { td { class: format!("{TD} text-[var(--text-muted)]"), colspan: "7", {t("dl.no_plate")} } }
                        }
                        for (i, p) in found.map(|f| f.tam).unwrap_or_default().into_iter().enumerate() {
                            tr {
                                key: "{i}",
                                class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                                onclick: {
                                    let id = p.id_don.clone();
                                    move |_| part.go.call(To::Order(id.clone()))
                                },
                                td { class: TD, button { class: "kt-lien", r#type: "button", {p.ma.clone()} } {fault_tag(p.tung_loi)} }
                                td { class: format!("{TD} whitespace-nowrap"), {p.ten.clone()} }
                                td { class: TD, {p.vat_lieu.clone()} }
                                td { class: format!("{TD} kd-phai"), {cell("", &p.do_day)} }
                                td { class: format!("{TD} kd-phai"), {cell("", &p.so_luong)} }
                                td { class: TD,
                                    if p.x.is_null() || p.y.is_null() {
                                        span { class: "text-[var(--text-muted)]", {t("dl.unwritten")} }
                                    } else {
                                        "{text(&p.x)}×{text(&p.y)}"
                                    }
                                }
                                td { class: TD, {p.khach.clone()} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The search in every chat.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Chats {
    typed: Signal<String>,
    find: Signal<String>,
}

impl Chats {
    pub fn hook() -> Chats {
        let typed = use_signal(String::new);
        let mut find = use_signal(String::new);
        use_settled_text(
            typed,
            use_callback(move |s: String| {
                if *find.peek() != s.trim() {
                    find.set(s.trim().to_owned());
                }
            }),
        );
        Chats { typed, find }
    }

    fn query(self) -> Option<Value> {
        let find = self.find.read().clone();
        let a = json!({ "hanh_dong": "tim-chat", "tim": find, "gioi_han": HITS });
        (!find.is_empty()).then(|| ask(ORDERS, a))
    }

    pub fn wanted(self) -> Vec<Value> {
        [Some(all_tables()), self.query()]
            .into_iter()
            .flatten()
            .collect()
    }
}

#[component]
pub(crate) fn ChatsView(state: Chats, part: Part) -> Element {
    let mut typed = state.typed;
    let find = (state.find)();
    let data = part.talk.data.read();
    let hits = state.query().and_then(|q| got::<Hits>(&data, &q));
    let all =
        got::<ahw_core::plugin_kho_dl::Tables>(&data, &all_tables()).and_then(|b| b.rows("chat"));
    drop(data);
    let status = match (&hits, all) {
        (Some(h), _) if h.cat_bot => {
            format!("{} {}", t("dl.first_hits"), h.tin.len())
        }
        (Some(h), _) => format!("{} {}", h.tin.len(), t("dl.messages_word")),
        (None, Some(n)) if find.is_empty() => {
            format!("{} {}", thousands(n), t("dl.messages_all"))
        }
        _ => String::new(),
    };
    rsx! {
        div { class: "kd-giua",
            p { class: "text-[var(--text-muted)]", {t("dl.chats_about")} }
            div { class: "flex shrink-0 flex-wrap items-center gap-2",
                div { class: "w-[340px] max-w-full",
                    input {
                        class: BOX,
                        r#type: "search",
                        "data-role": "dl-tim-chat",
                        "aria-label": t("dl.chats_find"),
                        placeholder: t("dl.chats_hint"),
                        value: typed(),
                        oninput: move |e| typed.set(e.value()),
                    }
                }
                span { class: "text-[var(--text-muted)]", role: "status", {status} }
            }
            div { class: "kd-cuon", "data-role": "dl-tin", "aria-busy": (!part.talk.settled).to_string(),
                match hits {
                    None if find.is_empty() => rsx! { p { class: "kd-trong", {t("dl.chats_type")} } },
                    None => rsx! { p { class: "kd-trong", role: "status", {t("plugintab.loading")} } },
                    Some(h) if h.tin.is_empty() => rsx! { p { class: "kd-trong", {t("dl.no_message")} } },
                    Some(h) => rsx! {
                        for (i, m) in h.tin.into_iter().enumerate() {
                            button {
                                key: "{i}",
                                class: "kd-tin kd-tin-nut",
                                r#type: "button",
                                onclick: {
                                    let to = match m.stt {
                                        Some(n) => To::Message(m.id_don.clone(), n),
                                        None => To::Order(m.id_don.clone()),
                                    };
                                    move |_| part.go.call(to.clone())
                                },
                                b { {m.ma.clone()} }
                                {fault_tag(m.tung_loi)}
                                span { class: NOTE, " "
                                    if !m.khach.is_empty() {
                                        "{m.khach} · "
                                    }
                                    "{when(&m.luc, &part.display)} · {m.nguoi}"
                                }
                                span { class: "block whitespace-pre-wrap break-words",
                                    for (on, words) in mark(&m.chu, &find) {
                                        if on {
                                            mark { {words} }
                                        } else {
                                            {words}
                                        }
                                    }
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}
