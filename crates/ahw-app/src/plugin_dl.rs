//! G21: the tab "Kho dữ liệu": the finished orders, their plates and chats, every table of the
//! store, the vectors, and what the store is made of. It asks the store one screen at a time.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ahw_core::plugin_kho::Kho;
use ahw_core::settings::SettingsStore;
use dioxus::prelude::*;
use serde_json::Value;

use crate::plugin_dl_bang::{Tables, TablesView};
use crate::plugin_dl_don::{Chats, ChatsView, Orders, OrdersView, Plates, PlatesView};
use crate::plugin_dl_ve::Overview;
use crate::plugin_dl_vec::{Vectors, VectorsView};
use crate::plugin_kho::{MAIN, focus};
use crate::plugin_kho_bang::{Note, Talk, toast_of, use_kept_talk};
use crate::plugin_kho_bc::{Desk, WhoBox};
use crate::plugin_kho_don::CHAT;
use crate::plugin_tab::Run;
use crate::strings::t;

/// An entry of the knowledge store, by the name an order writes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Known {
    Firm(String),
    Material(String),
    Work(String),
    Cases,
    /// The 8D sheet of the error with this ID.
    Fault(String),
}

/// Opens an entry of the knowledge store from the record of an order.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct KnowLink(pub Callback<Known>);

/// The ways out of the two store tabs.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Ways {
    /// Shows a tab of the store plugin.
    pub tab: Callback<&'static str>,
    /// The settings of the store plugin.
    pub settings: Callback<()>,
    pub workflow: Callback<()>,
    /// What the knowledge store shows next.
    pub know: Signal<Option<Known>>,
    /// The order the data store shows next.
    pub order: Signal<Option<Value>>,
    /// The order a person came from: its id and code.
    pub back: Signal<Option<(Value, String)>>,
}

pub(crate) const KNOWLEDGE: &str = "kho-tri-thuc";
pub(crate) const DATA: &str = "kho-du-lieu";

/// The parts of the screen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum To {
    Order(Value),
    Message(Value, i64),
    Table(String),
    Tab(usize),
}

pub(crate) const TABS: [&str; 6] = [
    "dl.orders",
    "dl.plates",
    "dl.chats",
    "dl.tables",
    "dl.vectors",
    "dl.overview",
];
pub(crate) const TABLES: usize = 3;
pub(crate) const VECTORS: usize = 4;

/// When the store last answered, in milliseconds since 1970: it outlives the screen, which is
/// built again each time the tab is opened. 0: not since AHW was started.
static HEARD: AtomicU64 = AtomicU64::new(0);

/// How the plugin says that its key was not filled in.
const NO_KEY: &str = "Chưa điền cài đặt";

/// Keeps the last value while the next one is on its way.
pub(crate) fn use_last<T: Clone + 'static>(now: Option<T>) -> Option<T> {
    let mut last = use_hook(|| CopyValue::new(None::<T>));
    if now.is_some() {
        last.set(now);
    }
    last.cloned()
}

#[component]
pub fn DataScreen(
    title: String,
    /// `None` while the first answer is on its way, or when it did not come (`lost`).
    kho: Option<Kho>,
    /// Why the last run did not reach the store.
    lost: Option<String>,
    run: EventHandler<Run>,
    on_retry: EventHandler<()>,
    disabled: bool,
    /// Goes up with every answer of the plugin.
    #[props(default)]
    rev: u32,
    /// The tab it opens with.
    #[props(default)]
    first: usize,
) -> Element {
    let display = crate::display::use_display();
    let settings = try_use_context::<Arc<SettingsStore>>();
    let desk = use_context_provider(|| {
        let mut d = Desk::new(String::new());
        d.on.set(true);
        d
    });
    let who_again = use_signal(|| 0u32);
    crate::company::use_person(desk.person, who_again);
    let vectors = Vectors::hook(settings.clone());
    let mut tab = use_signal(|| first);
    let mut orders = Orders::hook();
    let plates = Plates::hook();
    let chats = Chats::hook();
    let mut tables = Tables::hook();
    // The questions depend on what the store answered before: which order is the first, say.
    let answers = use_signal(serde_json::Map::new);
    let wanted = match tab() {
        0 => orders.wanted(&answers.read()),
        1 => plates.wanted(),
        2 => chats.wanted(),
        TABLES => tables.wanted(),
        VECTORS => vectors.wanted(&answers.read()),
        _ => vec![crate::plugin_dl_bang::all_tables()],
    };
    let made = use_callback(|()| {});
    let talk = use_kept_talk(wanted, kho.as_ref(), rev, disabled, run, made);
    use_effect(move || {
        let mut answers = answers;
        answers.set(talk.data.read().clone());
    });
    let opened = use_hook(|| rev);
    let answered = kho.as_ref().is_some_and(|k| k.hoi.is_some()) && rev != opened;
    use_effect(use_reactive!(|(rev, answered)| {
        let _ = rev;
        if answered {
            HEARD.store(crate::order_beat::now_ms(), Ordering::Relaxed);
        }
    }));

    let go = use_callback(move |to: To| match to {
        To::Order(id) => {
            orders.show(id);
            tab.set(0);
        }
        To::Message(id, stt) => {
            let mut message = desk.message;
            message.set(Some((ahw_core::plugin_kho_du::text(&id), stt)));
            orders.show(id);
            orders.part.set(CHAT);
            tab.set(0);
        }
        To::Table(name) => {
            tables.open(name);
            tab.set(TABLES);
        }
        To::Tab(i) => tab.set(i),
    });
    let ways = try_use_context::<Ways>();
    let know = use_callback(move |to: Known| {
        let Some(mut w) = ways else { return };
        let here = (*tab.peek() == 0)
            .then(|| orders.shown(&answers.peek()))
            .flatten();
        w.back.set(here);
        w.know.set(Some(to));
        w.tab.call(KNOWLEDGE);
    });
    use_context_provider(|| KnowLink(know));
    // Back from the knowledge store, to the very order.
    use_hook(|| {
        if let Some(mut w) = ways
            && let Some(id) = w.order.take()
        {
            orders.show(id);
        }
    });
    let turn = use_callback(move |to: usize| {
        tab.set(to);
        focus(&format!("#dl-tab-{to}"));
    });
    let retry = {
        let ready = kho.is_some();
        use_callback(move |()| {
            if ready {
                talk.again.call(());
            } else {
                on_retry.call(());
            }
        })
    };
    let busy = disabled || !talk.settled;
    let part = Part {
        talk,
        disabled,
        display,
        go,
    };
    let heard = Some(HEARD.load(Ordering::Relaxed)).filter(|h| *h > 0);
    let status = match (&lost, heard) {
        (Some(_), _) => t("dl.off_line").to_owned(),
        (None, Some(at)) => format!("{} {}", t("dl.from_server"), crate::order_beat::clock(at)),
        (None, None) => String::new(),
    };
    rsx! {
        div {
            class: "kt kd relative flex min-h-0 min-w-0 flex-1 flex-col gap-3 text-[13px] [container-type:inline-size]",
            "data-role": "kho-du-lieu",
            "aria-busy": busy.to_string(),
            div { class: "kt-dau",
                h2 { class: "mr-auto truncate text-base font-semibold", {title} }
                if lost.is_none() {
                    button {
                        class: "kt-lien min-w-0 truncate text-xs",
                        r#type: "button",
                        "data-role": "kho-nguoi",
                        title: t("kho.who_change"),
                        onclick: move |_| {
                            let mut asking = desk.asking;
                            asking.set(true);
                        },
                        {t("kho.who_is")} ": "
                        {Some((desk.person)()).filter(|p| !p.is_empty()).unwrap_or_else(|| t("kho.who_none").to_owned())}
                    }
                }
                span { class: "text-[var(--text-muted)]", role: "status", "data-role": "dl-gio", {status} }
            }
            if let Some(why) = lost {
                {lost_box(&why, heard, disabled, retry, ways)}
            } else {
                div {
                    class: "flex shrink-0 gap-0.5 overflow-x-auto border-b border-[var(--border-c)]",
                    role: "tablist",
                    "aria-label": t("kho.parts"),
                    for (i, one) in TABS.into_iter().enumerate() {
                        button {
                            id: "dl-tab-{i}",
                            class: if i == tab() {
                                "shrink-0 whitespace-nowrap border-b-2 border-[var(--accent-c)] px-3 py-2 font-semibold text-[var(--text)] focus-visible:outline-offset-[-2px]"
                            } else {
                                "shrink-0 whitespace-nowrap border-b-2 border-transparent px-3 py-2 font-semibold text-[var(--text-muted)] hover:text-[var(--text)] focus-visible:outline-offset-[-2px]"
                            },
                            r#type: "button",
                            role: "tab",
                            "aria-selected": (i == tab()).to_string(),
                            tabindex: if i == tab() { "0" } else { "-1" },
                            onclick: move |_| turn.call(i),
                            onkeydown: move |e: KeyboardEvent| {
                                let step = match e.key() {
                                    Key::ArrowRight => 1,
                                    Key::ArrowLeft => TABS.len() - 1,
                                    _ => return,
                                };
                                e.prevent_default();
                                turn.call((i + step) % TABS.len());
                            },
                            {t(one)}
                        }
                    }
                }
                div { class: "kd-than", role: "tabpanel", "aria-labelledby": "dl-tab-{tab()}",
                    if kho.is_none() {
                        Note { words: t("plugintab.loading"), loading: true }
                    } else {
                        match tab() {
                            0 => rsx! { OrdersView { state: orders, part } },
                            1 => rsx! { PlatesView { state: plates, part } },
                            2 => rsx! { ChatsView { state: chats, part } },
                            TABLES => rsx! { TablesView { state: tables, part } },
                            VECTORS => rsx! { VectorsView { state: vectors, part } },
                            _ => rsx! { Overview { part } },
                        }
                    }
                }
                if let Some(why) = (talk.refused)() {
                    p { class: "shrink-0 break-words text-[var(--err)]", role: "alert", "data-role": "kho-loi", {why} }
                }
                // Names of drawings and the work on plates: each is taken back by the tool that wrote it.
                {toast_of((talk.by)(), talk, disabled)}
            }
            if (desk.asking)() {
                WhoBox { desk, again: who_again }
            }
        }
    }
}

/// What each part of the screen gets.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Part {
    pub talk: Talk,
    pub disabled: bool,
    pub display: ahw_core::format::Display,
    pub go: Callback<To>,
}

/// In place of everything: old lists would look as if they were new.
fn lost_box(
    why: &str,
    heard: Option<u64>,
    disabled: bool,
    retry: Callback<()>,
    ways: Option<Ways>,
) -> Element {
    let no_key = why.contains(NO_KEY);
    rsx! {
        div { class: "kd-loi", role: "alert", "data-role": "plugin-tab-error",
            h3 { class: "text-[17px] font-semibold", {t(if no_key { "dl.no_key" } else { "dl.lost" })} }
            if no_key {
                p { class: "text-[var(--text-muted)]", {t("dl.no_key_why")} }
                div { class: "flex flex-wrap justify-center gap-2",
                    if let Some(w) = ways {
                        button { class: MAIN, r#type: "button", "data-role": "dl-cai-dat", onclick: move |_| w.settings.call(()), {t("dl.open_settings")} }
                    }
                    button { class: crate::plugin_kho::BTN, r#type: "button", "data-role": "plugin-tab-retry", disabled, onclick: move |_| retry.call(()), {t("plugintab.retry")} }
                }
            } else {
                p { class: "text-[var(--text-muted)]",
                    {t("dl.lost_why")}
                    if let Some(at) = heard {
                        " " {t("dl.last_heard")} " {crate::order_beat::clock(at)}."
                    }
                    " " {t("dl.lost_do")}
                }
                p { class: "break-words text-xs text-[var(--text-muted)]", {why.to_owned()} }
                button { class: MAIN, r#type: "button", "data-role": "plugin-tab-retry", disabled, onclick: move |_| retry.call(()), {t("plugintab.retry")} }
            }
        }
    }
}

/// A line of a tree: a dot, the name, how many.
pub(crate) fn branch(
    color: &'static str,
    name: &str,
    count: Option<u64>,
    on: bool,
    open: Option<bool>,
    title: Option<String>,
    pick: Callback<()>,
) -> Element {
    rsx! {
        button {
            class: "kt-dong kt-con",
            r#type: "button",
            "data-role": "nhanh-{name}",
            title,
            "aria-current": on.then_some("true"),
            "aria-expanded": open.map(|o| o.to_string()),
            onclick: move |_| pick.call(()),
            span {
                i { class: "kt-o", style: "--c: var({color})", "aria-hidden": "true" }
                {name.to_owned()}
            }
            if let Some(n) = count {
                span { class: "kt-so", {crate::plugin_kho_muc::thousands(n)} }
            }
        }
    }
}

pub(crate) const GREEN: &str = "--kt-c3";
pub(crate) const BLUE: &str = "--kt-c1";
pub(crate) const RUST: &str = "--kt-c2";
pub(crate) const WARN: &str = "--warn";

/// Pressed while it is on.
pub(crate) fn pill(name: &'static str, on: bool, pick: Callback<()>) -> Element {
    rsx! {
        button { r#type: "button", "data-role": name, "aria-pressed": on.to_string(), onclick: move |_| pick.call(()), {t(name)} }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use ahw_core::plugin_kho::Done;
    use ahw_core::plugin_kho_du::text;
    use serde_json::json;

    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::hands::Page;
    use crate::plugin_tab::Target;

    thread_local! {
        static SENT: RefCell<Vec<Value>> = const { RefCell::new(vec![]) };
        static VECTOR_ON: Cell<bool> = const { Cell::new(true) };
        /// A store that knows which orders once had an error.
        static FAULTS: Cell<bool> = const { Cell::new(false) };
        static WENT: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
    }

    fn order(id: i64) -> Value {
        json!({ "ma_id": format!("D-DON-{id:04}"), "id": id, "ma": (900_000 + id).to_string(),
            "khach": "Khách A › Chi nhánh 1", "ngay_hoan_thanh": "2026-12-24", "so_tam": 1,
            "so_can_xem": if id == 2 { 1 } else { 0 }, "so_tin": 1, "da_chot": id == 1, "thu_muc": "D:\\khong-co" })
    }

    fn record(id: &str, set: &str) -> Value {
        json!({ "id": id, "bo": set, "id_don": 1, "ma": "900001", "khach": "Khách A", "ten": format!("tấm {id}"),
            "loai": "Bản vẽ", "document": "Bản vẽ tay", "vat_lieu": "SPCC", "do_day": 1.6, "ngay": "2026-12-24",
            "stt": 5, "anh": false, "co_vector": VECTOR_ON.get() })
    }

    /// What the store answers, for the questions of the screen.
    fn store(tool: &str, a: &Value) -> Value {
        match (tool, a["hanh_dong"].as_str().unwrap_or_default()) {
            ("kho-don", "ds") if a["tung_loi"] == true => {
                let mut one = order(3);
                one["tung_loi"] = json!([{ "ma_id": "D-LOI-0001", "noi_dung": "Thiếu lỗ" }]);
                json!({ "tong": 1, "don": [one] })
            }
            ("kho-don", "ds") => {
                let all: Vec<Value> = match a["tu"].as_u64() {
                    _ if a["tim"] == "không có" => vec![],
                    Some(0) | None => (1..=60).map(order).collect(),
                    Some(_) => (61..=63).map(order).collect(),
                };
                json!({ "tong": if all.is_empty() { 0 } else { 63 }, "don": all })
            }
            ("kho-don", "dem") => {
                json!({ "tung_loi": FAULTS.get().then_some(1), "tong": 63, "can_xem": 1, "chua_chot": 62,
                "thang": [{ "thang": "2026-12", "so": 60 }, { "thang": null, "so": 3 }],
                "cong_ty": [{ "ten": "Khách A", "so": 61, "con": [{ "ten": "Chi nhánh 1", "so": 61 }] }, { "ten": null, "so": 2, "con": [] }] })
            }
            ("kho-don", "xem") => {
                json!({ "don": order(a["id"].as_i64().unwrap()),
                "tam": [{ "ten": "T-1", "vat_lieu": "SPCC", "do_day": 1.6, "so_luong": 2, "hinh": { "trang_thai": "da_tach" } }],
                "chat": [{ "stt": 5, "nguoi": "An", "chu": "nội dung tin năm" }] })
            }
            ("kho-don", "tim-tam") => {
                json!({ "tong": 1, "tam": [{ "ten": "T-9", "ma": "900007", "id_don": 7, "vat_lieu": "SPCC", "do_day": 1.6, "so_luong": 2, "khach": "Khách A", "tung_loi": FAULTS.get() }] })
            }
            ("bang-kho", "ds") => {
                json!({ "bang": [{ "bang": "don", "ten": "Đơn", "nhom": "don", "so_dong": 63 },
                { "bang": "tam", "ten": "Tấm", "nhom": "don", "so_dong": 1234 }, { "bang": "chat", "ten": "Tin nhắn", "nhom": "don", "so_dong": 99 },
                { "bang": "vector", "ten": "Vector", "nhom": "don", "so_dong": 8 }],
                "noi": [{ "tu": "tam", "cot": "id_don", "den": "don", "cot_den": "id" }] })
            }
            ("bang-kho", "cot") => {
                json!({ "cot": [{ "cot": "id_don", "ten": "", "kieu": "BIGINT", "khoa": true, "noi": { "bang": "don", "ten": "Đơn" }, "trong": 0 }],
                "toi": [{ "tu": "tam", "cot": "id_don", "den": "don", "cot_den": "id" }], "den": [] })
            }
            ("bang-kho", "doc") => {
                json!({ "tong": 1, "cot": [{ "cot": "id_don", "kieu": "BIGINT" }, { "cot": "ten", "ten": "Tên", "kieu": "VARCHAR" }], "dong": [[4, "T-1"]] })
            }
            ("vector", "bo") => {
                let on = VECTOR_ON.get();
                let made = if on { 2 } else { 0 };
                let sets = ["trang", "anh", "chat", "hinh", "mo_ta"];
                json!({ "bat": on, "ly_do": "", "bo": sets.map(|b| json!({ "bo": b, "so": 2, "co_vector": made })) })
            }
            ("kho-don", "chua-ro") => {
                let plate = |id: &str, order: i64| {
                    json!({ "id": id, "id_don": order, "ma": (900_000 + order).to_string(), "khach": "Khách A", "ten_tam": format!("T{id}"),
                        "vat_lieu": "SS400", "do_day": 3.2, "anh": false, "vi_sao": "CSV ghi m" })
                };
                json!({ "tong": 120, "tam": [plate("H-1", 2), plate("H-2", 2), plate("H-3", 1)] })
            }
            ("vector", "so-do") if a["bo"] == "hinh" => {
                json!({ "tong": 1, "diem": [{ "id": "H-9", "ten": "T-9", "id_don": 1, "nhom": 1, "noi": "SPCC" }], "canh": [], "nhom_theo": "gia_cong",
                "nhom": [{ "ho": "Tạo hình", "ten": "Cuộn", "so": 1 }, { "ho": "", "ten": "Chưa rõ", "so": 120 }] })
            }
            ("vector", "so-do") => {
                json!({ "tong": 2, "diem": [{ "id": "V-1", "ten": "tấm V-1", "id_don": 1, "nhom": 0, "noi": "SPCC" }, { "id": "V-2", "ten": "tấm V-2", "id_don": 1, "nhom": 0, "noi": "SPCC" }],
                "canh": [{ "a": 0, "b": 1, "loai": "don" }], "nhom": [{ "ten": "Tròn có lỗ, thép", "so": 2 }] })
            }
            ("vector", "ds") => {
                json!({ "tong": 1, "ban_ghi": [record("V-1", a["bo"].as_str().unwrap())] })
            }
            ("vector", "xem") => {
                let mut r = record(a["id"].as_str().unwrap(), "trang");
                r["vec"] = json!([0.012, -0.034, 0.01, 0.02, 0.03, 0.04, 0.05, 0.06]);
                if a["id"] == "H-9" {
                    r["gia_cong"] =
                        json!({ "loai": ["Pitchi"], "vi": "chữ trên bản vẽ", "chua_ro": null });
                } else if a["id"].as_str().is_some_and(|id| id.starts_with("H-")) {
                    r["gia_cong"] =
                        json!({ "loai": [], "vi": "", "chua_ro": "CSV ghi m, bản vẽ trống" });
                }
                r
            }
            ("vector", "giong" | "tim") => {
                json!({ "ket_qua": [{ "ban_ghi": record("V-2", "trang"), "tung_loi": FAULTS.get(), "diem": 0.91, "vi_sao": { "hinh": 0.93, "vat_lieu": 1.0, "do_day": 1.0 } }] })
            }
            ("ban-ve", "ds") => {
                let one = |id: &str, ten: Value, khach: Value| {
                    json!({ "id": id, "ten": ten, "khach": khach, "tep": "V-1.pdf", "cong_trinh": id == "B-2", "so_don": 2,
                        "don": [{ "id": 2, "ma": "900002", "ngay": "2026-12-25" }, { "id": 1, "ma": "900001", "ngay": null }],
                        "ngay": "2026-12-25", "so_tep": 2, "pdf": true, "cad": id == "B-1" })
                };
                let all = if a["chua_ro"] == true {
                    vec![one(
                        "?|3|1-Bản vẽ khách/Drawing1.dxf",
                        Value::Null,
                        Value::Null,
                    )]
                } else if a["tim"] == "không có" {
                    vec![]
                } else {
                    vec![
                        one("B-1", json!("Dầm №6"), json!("Khách A")),
                        one("B-2", json!("47121-51"), json!("Khách A")),
                    ]
                };
                json!({ "tong": all.len(), "ban_ve": all, "cong_ty": [{ "ten": "", "so": 0 }, { "ten": "Khách A", "so": 2 }],
                    "dem": { "tong_ten": 2, "chua_ro": 1 } })
            }
            ("ban-ve", "xem") => {
                let file = |id: i64, kind: &str, kieu: Value| {
                    json!({ "id_don": id, "phan": "1-Bản vẽ khách", "tep": format!("V-{id}.{}", if kind == "CAD" { "dxf" } else { "pdf" }), "loai": kind, "ten": "Dầm №6",
                        "nguon": "tên tệp", "nguoi_sua": id == 2, "kieu": kieu, "ngay": "2026-12-25", "duong_dan": "D:\\khong-co\\v",
                        "don": [{ "id": id, "ma": (900_000 + id).to_string(), "ngay": null, "tep": "V", "duong_dan": "D:\\khong-co\\v" }],
                        "nhac": if kind == "CAD" { json!("CAD có thể khác PDF, làm theo PDF") } else { Value::Null },
                        "trang": if kind == "PDF" { json!(["trang|1|1-Bản vẽ khách/V-1.pdf#1"]) } else { Value::Null } })
                };
                let (id, ten) = match a["id"].as_str() {
                    Some("B-2") => ("B-2", "47121-51"),
                    _ => ("B-1", "Dầm №6"),
                };
                json!({ "id": id, "ten": ten, "khach": "Khách A", "tep": "V-1.pdf", "cong_trinh": false, "so_don": 2,
                    "don": [{ "id": 2, "ma": "900002", "ngay": "2026-12-25" }], "ngay": null, "so_tep": 2, "pdf": true, "cad": true,
                    "ban": [file(1, "PDF", Value::Null), file(2, "CAD", json!("差し替え"))],
                    "gan_giong": [{ "id": "B-5", "ten": "Dầm №5", "so_don": 1 }] })
            }
            ("ban-ve", "so-do") => {
                json!({ "tong": 2, "diem": [{ "id": "B-2", "ten": "47121-51", "id_don": 1, "nhom": null, "co": 1, "noi": null }, { "id": "B-1", "ten": "Dầm №6", "id_don": 1, "nhom": null, "co": 2, "noi": "Khách A" }],
                    "canh": [{ "a": 0, "b": 1, "loai": "don" }], "nhom": [] })
            }
            ("vector", "trien-khai") => json!({ "b64": null }),
            ("vector", "anh") => json!({ "mime": "image/jpeg", "b64": "AAAA" }),
            _ => Value::Null,
        }
    }

    /// The tab in front of a store that answers at once.
    #[component]
    fn Shown(first: usize, order: Option<i64>) -> Element {
        use_context_provider(|| Ways {
            tab: Callback::new(|t: &'static str| WENT.with_borrow_mut(|w| w.push(t.into()))),
            settings: Callback::new(|()| WENT.with_borrow_mut(|w| w.push("settings".into()))),
            workflow: Callback::new(|()| {}),
            know: Signal::new(None),
            order: Signal::new(order.map(Value::from)),
            back: Signal::new(None),
        });
        let mut hoi = use_signal(|| None);
        let mut rev = use_signal(|| 0u32);
        let mut xong = use_signal(|| None);
        let run = move |r: Run| {
            let Target::Query(stdin) = r.target else {
                return;
            };
            let said = (stdin["hoi"].as_array().unwrap().iter())
                .map(|q| {
                    let v = store(q["cong_cu"].as_str().unwrap(), &q["args"]);
                    (q["khoa"].as_str().unwrap().to_owned(), v)
                })
                .collect();
            xong.set(stdin["lenh"].is_object().then(|| Done {
                ban: 0,
                viec: "Sửa tên bản vẽ".into(),
                su: 7,
                ..Done::default()
            }));
            SENT.with_borrow_mut(|all| all.push(stdin));
            hoi.set(Some(said));
            rev += 1;
        };
        let kho = Kho {
            hoi: hoi(),
            xong: xong(),
            ..Kho::default()
        };
        rsx! { DataScreen { title: "Kho dữ liệu", kho, lost: None, run, on_retry: |()| {}, disabled: false, rev: rev(), first } }
    }

    fn page(first: usize) -> Page {
        VECTOR_ON.set(true);
        SENT.with_borrow_mut(Vec::clear);
        WENT.with_borrow_mut(Vec::clear);
        match first {
            0 => Page::new(|| rsx! { Shown { first: 0, order: None } }),
            1 => Page::new(|| rsx! { Shown { first: 1, order: None } }),
            2 => Page::new(|| rsx! { Shown { first: 2, order: None } }),
            3 => Page::new(|| rsx! { Shown { first: 3, order: None } }),
            4 => Page::new(|| rsx! { Shown { first: 4, order: None } }),
            _ => Page::new(|| rsx! { Shown { first: 5, order: None } }),
        }
    }

    /// Every question sent so far, as `tool action`.
    fn asked() -> Vec<String> {
        SENT.with_borrow(|all| {
            (all.iter().flat_map(|s| s["hoi"].as_array().unwrap()))
                .map(|q| format!("{} {}", text(&q["cong_cu"]), text(&q["args"]["hanh_dong"])))
                .collect()
        })
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    #[test]
    fn the_first_order_is_open_and_only_its_tab_was_asked_for() {
        let h = page(0).html();
        assert_controls_named(&h);
        holds(
            &h,
            &[
                "63 đơn",
                "Tất cả đơn",
                "Có tấm cần xem",
                "Theo tháng xong",
                "12/2026",
                "Chưa ghi ngày xong",
                "Theo công ty",
                "Xem thêm 3 đơn",
                "900060",
                "Xong 24/12/2026",
                "Tệp nằm trên máy chủ",
            ],
        );
        assert!(!h.contains("900061"), "{h}");
        let mut all = asked();
        all.sort();
        assert_eq!(all, ["kho-don dem", "kho-don ds", "kho-don xem"]);
    }

    #[test]
    fn more_orders_come_after_those_on_the_screen() {
        let mut p = page(0);
        p.press("dl-them");
        let h = p.html();
        holds(&h, &["900001", "900063"]);
        assert!(!h.contains("Xem thêm 3 đơn"), "{h}");
    }

    #[test]
    fn the_orders_also_stand_as_a_table() {
        let mut p = page(0);
        p.press("dl-dang");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["dl-bang-don", "Ngày xong", "24/12/2026", "Chưa chốt"]);
    }

    /// Back from the knowledge store the very order stands there, wherever it is in the list.
    #[test]
    fn an_order_asked_for_is_the_one_shown() {
        SENT.with_borrow_mut(Vec::clear);
        let mut p = Page::new(|| rsx! { Shown { first: 0, order: Some(500) } });
        holds(&p.html(), &["900500"]);
        // A name in it leads to its entry.
        WENT.with_borrow_mut(Vec::clear);
        p.press("kho-phan-0");
        assert!(WENT.with_borrow(Vec::is_empty));
    }

    /// G26: a branch of its own, and the mark beside every code; an older store has neither.
    #[test]
    fn the_orders_that_had_errors_stand_in_a_branch_and_are_marked() {
        FAULTS.set(false);
        assert!(!page(0).html().contains("Từng lỗi"));
        assert!(!page(1).html().contains("kho-tung-loi"));
        FAULTS.set(true);
        let mut p = page(0);
        assert!(!p.html().contains("kho-tung-loi"));
        p.press("nhanh-Từng lỗi");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["1 đơn", "900003", "kho-tung-loi"]);
        p.press("dl-dang");
        holds(&p.html(), &["dl-bang-don", "kho-tung-loi"]);
        holds(&page(1).html(), &["900007", "kho-tung-loi"]);
        holds(&page(4).html(), &["tấm V-2", "kho-tung-loi"]);
        FAULTS.set(false);
    }

    #[test]
    fn plates_are_listed_with_their_order() {
        let h = page(1).html();
        assert_controls_named(&h);
        holds(&h, &["dl-bang-tam", "900007", "T-9", "1 tấm", "1,6"]);
    }

    #[test]
    fn chats_say_how_many_messages_there_are_before_a_search() {
        let h = page(2).html();
        assert_controls_named(&h);
        holds(&h, &["99 tin trong kho", "Gõ chữ cần tìm."]);
    }

    #[test]
    fn a_table_opens_from_the_diagram_with_its_rows_columns_and_links() {
        let mut p = page(3);
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["dl-so-do-bang", "dl-hop-tam", "tam · 1.234 dòng"]);
        assert!(!h.contains("dl-hop-khuon"), "{h}");
        p.press("dl-hop-tam");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["Chỉ xem", "T-1", "Lọc trong bảng này", "bigint"]);
    }

    #[test]
    fn the_vectors_show_the_map_the_record_and_why_things_are_alike() {
        let h = page(4).html();
        assert_controls_named(&h);
        holds(
            &h,
            &[
                "3 điểm · 1 nhóm",
                "Tròn có lỗ, thép",
                "tấm V-1",
                "91%",
                "hình 0,93 · cùng vật liệu · dày 1,6",
                "768 số",
            ],
        );
    }

    /// All records and a colour for each group, until the person says otherwise.
    #[test]
    fn the_map_asks_for_every_record_and_colours_the_groups() {
        let h = page(4).html();
        holds(
            &h,
            &[
                "dl-bao-nhieu",
                "Số điểm: Tất cả",
                "Gần nhau là giống nhau",
                "--kd-g0",
            ],
        );
        assert!(
            !h.contains("Giống từ"),
            "nothing is joined by likeness: {h}"
        );
        assert!(!h.contains("Tô màu"), "colours are always on: {h}");
        let many = SENT.with_borrow(|all| {
            (all.iter().flat_map(|s| s["hoi"].as_array().unwrap()))
                .find(|q| q["args"]["hanh_dong"] == "so-do")
                .map(|q| q["args"]["so"].clone())
        });
        assert_eq!(many, Some(json!(0)));
    }

    /// The button that hides the names of the large points: what it says, and whether they are shown.
    fn names_button(h: &str) -> Option<(&str, bool)> {
        let (_, h) = h.split_once("data-role=\"dl-ten-lon\"")?;
        let (tag, h) = h.split_once('>')?;
        Some((h.split('<').next()?, tag.contains("aria-pressed=\"true\"")))
    }

    #[test]
    fn the_names_of_the_large_points_are_hidden_by_a_button_and_stay_so() {
        thread_local! {
            static STORE: RefCell<Option<Arc<SettingsStore>>> = const { RefCell::new(None) };
        }
        fn app() -> Element {
            use_context_provider(|| STORE.with_borrow(|s| s.clone().unwrap()));
            rsx! { Shown { first: 4, order: None } }
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let open = || STORE.set(Some(Arc::new(SettingsStore::open(&file).0)));
        open();
        VECTOR_ON.set(true);
        let mut p = Page::new(app);
        assert_eq!(names_button(&p.html()), Some(("Tên vật liệu", true)));
        p.press("dl-ten-lon");
        assert_eq!(names_button(&p.html()), Some(("Tên vật liệu", false)));
        assert_controls_named(&p.html());
        // By company it is their names; without large points there is nothing to hide.
        p.choose("dl-noi-theo", "khach");
        assert_eq!(names_button(&p.html()), Some(("Tên công ty", false)));
        p.choose("dl-noi-theo", "khong");
        assert_eq!(names_button(&p.html()), None);
        // The next start reads it from the file.
        open();
        let mut p = Page::new(app);
        assert_eq!(names_button(&p.html()), Some(("Tên vật liệu", false)));
        p.press("dl-ten-lon");
        open();
        assert_eq!(
            names_button(&Page::new(app).html()),
            Some(("Tên vật liệu", true))
        );
    }

    #[test]
    fn a_store_without_vectors_says_so_and_still_compares_drawings() {
        VECTOR_ON.set(false);
        SENT.with_borrow_mut(Vec::clear);
        let h = Page::new(|| rsx! { Shown { first: 4, order: None } }).html();
        holds(
            &h,
            &[
                "dl-chua-bat",
                "Chưa có vector nào",
                "Tấm đã làm vẫn so được",
            ],
        );
        assert_eq!(asked(), ["vector bo", "bang-kho doc"]);
    }

    /// The names need no vector, and nothing is asked about them before they are opened.
    fn names() -> Page {
        VECTOR_ON.set(false);
        SENT.with_borrow_mut(Vec::clear);
        let mut p = Page::new(|| rsx! { Shown { first: 4, order: None } });
        assert!(!asked().iter().any(|q| q.starts_with("ban-ve")));
        p.press("nhanh-Bản vẽ theo tên");
        p
    }

    #[test]
    fn the_drawings_stand_by_name_with_their_orders_and_versions() {
        let h = names().html();
        assert_controls_named(&h);
        holds(
            &h,
            &[
                "Tấm đã làm",
                "Chưa rõ tên",
                "Khách A",
                "Chưa ghi công ty",
                "Dầm №6",
                "900002",
                "PDF, CAD (2)",
                "Bản đầu",
                "差し替え",
                "CAD có thể khác PDF, làm theo PDF",
                "Dầm №5",
                "Máy không tự gộp",
                "data:image/jpeg;base64,AAAA",
                // The files are on the server, so there is nothing to open here.
                "dl-tep-xa",
            ],
        );
        assert!(!h.contains("dl-mo-tep"), "{h}");
        // The newest version is on top.
        assert!(h.find("V-2.dxf") < h.find("V-1.pdf"), "{h}");
        // Each file says its own kind.
        assert!(h.contains(">CAD<") && h.contains(">PDF<"), "{h}");
    }

    #[test]
    fn the_drawings_also_stand_on_a_map_without_likeness() {
        let mut p = names();
        p.press("dl.v_points");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["dl-so-do", "2 bản vẽ", "Cùng một đơn", "Dầm №6"]);
        assert_eq!(names_button(&h), None);
        assert!(!h.contains('%'), "{h}");
    }

    /// The map begins with another drawing than the list does.
    #[test]
    fn the_drawing_shown_stays_between_the_list_and_the_map() {
        let mut p = names();
        for how in ["dl.v_points", "dl.n_list"] {
            p.press(how);
            holds(&p.html(), &["Dầm №6</h3>"]);
        }
        // A file without a name is not on the map, so the map shows its own first.
        p.press("nhanh-Chưa rõ tên");
        p.press("dl.v_points");
        holds(&p.html(), &["47121-51</h3>"]);
    }

    #[test]
    fn a_name_is_written_for_one_file_of_one_order_by_a_person() {
        let mut p = names();
        p.press("dl-sua-ten");
        p.write("dl-ten-moi", " Dầm №7 ");
        p.press("dl-luu-ten");
        // Nobody said who they are yet.
        holds(&p.html(), &["kho-ai"]);
        crate::company::SIGNED_IN.set("An".to_owned());
        p.press("kho-ai-doc");
        let sent = SENT.with_borrow(|all| Value::from(all.clone()).to_string());
        holds(
            &sent,
            &[
                "\"sua-ten\"",
                "\"ten\":\"Dầm №7\"",
                "\"tep\":\"V-1.pdf\"",
                "\"thay_mat\":\"An\"",
            ],
        );
        // Taken back by the only tool this tab may change names with.
        p.press("kho-hoan-tac");
        let last = SENT.with_borrow(|all| all.last().unwrap()["lenh"].clone());
        assert_eq!(last["cong_cu"], "ban-ve");
        assert_eq!(
            (&last["args"]["hanh_dong"], &last["args"]["su"]),
            (&json!("hoan-tac"), &json!(7))
        );
    }

    /// G21, 2027-01-01: the store does not guess the work on a plate; a person marks the plates and says it.
    #[test]
    fn a_person_says_the_work_of_the_plates_nobody_knows() {
        let last = || SENT.with_borrow(|all| all.last().unwrap()["lenh"].clone());
        crate::company::SIGNED_IN.set("An".to_owned());
        let mut p = page(4);
        assert!(
            !p.html().contains("dl-muc-chua-ro"),
            "only plates have work"
        );
        p.press("nhanh-Tấm đã làm");
        let h = p.html();
        assert_controls_named(&h);
        holds(
            &h,
            &[
                "Chưa rõ gia công · 120",
                "dl-nhom-chua-ro",
                "chữ trên bản vẽ",
                "Pitchi",
            ],
        );

        // One the machine told wrong is put right on its own record.
        p.press("dl-sua-loai");
        p.press("dl-loai-3");
        p.press("dl-loai-0");
        p.press("dl-luu-loai");
        let sent = last();
        assert_eq!(sent["cong_cu"], "kho-don");
        assert_eq!(sent["args"]["hanh_dong"], "gia-cong");
        assert_eq!(sent["args"]["loai"], json!(["Cuộn"]));
        assert_eq!(sent["args"]["dau_vet"]["thay_mat"], "An");
        p.press("kho-hoan-tac");
        assert_eq!(
            last()["cong_cu"],
            "kho-don",
            "taken back by the tool that wrote it"
        );

        // Left open there, the kinds of that plate do not come along.
        p.press("dl-sua-loai");
        p.press("dl-nhom-chua-ro");
        let h = p.html();
        assert_controls_named(&h);
        holds(
            &h,
            &[
                "900002",
                "2 tấm",
                "TH-1",
                "SS400, dày 3,2",
                "CSV ghi m, bản vẽ trống",
                "3 / 120 tấm",
                "Chưa chọn tấm nào.",
            ],
        );
        // Beside the list stands the page of our PDF with this plate, asked for it alone.
        holds(&h, &["Bản triển khai", "Kho chưa có PDF triển khai"]);
        assert_eq!(
            (asked().iter())
                .filter(|q| *q == "vector trien-khai")
                .count(),
            1
        );
        p.choose("dl-chon-TH-1", "true");
        p.choose("dl-chon-TH-3", "true");
        holds(&p.html(), &["Đã chọn 2 tấm."]);
        // Only cut goes with no other kind.
        p.press("dl-loai-6");
        p.press("dl-loai-8");
        p.press("dl-loai-4");
        p.press("dl-loai-6");
        p.press("dl-xac-nhan-loai");
        let sent = last();
        assert_eq!(sent["args"]["loai"], json!(["Bẻ", "Tarô"]));
        assert_eq!(
            sent["args"]["tam"],
            json!([{ "id": 2, "ten_tam": "TH-1" }, { "id": 1, "ten_tam": "TH-3" }])
        );
    }

    #[test]
    fn the_overview_counts_the_tables() {
        let h = page(5).html();
        assert_controls_named(&h);
        holds(&h, &["Đường đi của một đơn", "1.234", "Kho gồm những gì"]);
    }

    #[component]
    fn Lost(why: String) -> Element {
        rsx! { DataScreen { title: "Kho dữ liệu", kho: Kho::default(), lost: why, run: |_: Run| {}, on_retry: |()| {}, disabled: false } }
    }

    fn lost(why: &str) -> String {
        let mut dom = VirtualDom::new_with_props(Lost, LostProps { why: why.into() });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    /// Old lists would look as if they were new.
    #[test]
    fn a_lost_store_shows_why_and_no_list() {
        let h = lost("Không nối được máy chủ.");
        holds(
            &h,
            &[
                "Chưa nối được kho trên máy chủ",
                "Không nối được máy chủ.",
                "Thử lại",
                "Mất kết nối",
            ],
        );
        assert!(!h.contains("role=\"tablist\""), "{h}");
    }

    #[test]
    fn a_machine_without_the_key_is_told_so_without_the_name_of_the_setting() {
        let h = lost("Chưa điền cài đặt «Khóa truy cập».");
        holds(&h, &["Máy này chưa có khóa của kho"]);
        assert!(!h.contains("Khóa truy cập"), "{h}");
    }

    /// The tab is drawn anew once it has loaded; the entry and the way back must outlive that.
    #[test]
    fn the_way_back_to_the_order_waits_for_the_knowledge_store() {
        fn app() -> Element {
            use_context_provider(|| Ways {
                tab: Callback::new(|_: &'static str| {}),
                settings: Callback::new(|()| {}),
                workflow: Callback::new(|()| {}),
                know: Signal::new(Some(Known::Material("SPCC".into()))),
                order: Signal::new(None),
                back: Signal::new(Some((Value::from(1), "900001".into()))),
            });
            let mut kho = use_signal(|| None::<Kho>);
            rsx! {
                crate::plugin_kho::KhoScreen {
                    key: "{kho().is_some()}",
                    title: "Kho tri thức", kho: kho(), lost: None, run: |_: Run| {}, on_retry: |()| {}, disabled: false,
                }
                button { id: "loaded", onclick: move |_| kho.set(Some(Kho::default())), "x" }
            }
        }
        let mut p = Page::new(app);
        assert!(!p.html().contains("kho-ve-don"));
        p.press("loaded");
        holds(&p.html(), &["Quay lại đơn 900001"]);
    }
}
