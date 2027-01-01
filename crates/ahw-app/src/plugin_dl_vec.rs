//! G21: the vectors of the data store: the map of points, the way a file goes, its pages, its
//! records, and what is most alike.

use std::collections::BTreeSet;
use std::sync::Arc;

use ahw_core::plugin_kho_dl::{
    Cad, Collection, Collections, Found, Map as Cloud, Picture, Record, Records, Similar,
    TABLES as TOOL, TablePage, UNCLEAR, Unclear, VECTOR, Whole, ask, got, is_code, measure,
};
use ahw_core::plugin_kho_du::{ORDERS, text};
use ahw_core::settings::{MAP_POINTS, Settings, SettingsStore};
use dioxus::document::Eval;
use dioxus::prelude::*;
use serde_json::{Map, Value, json};

use crate::plugin_dl::{GREEN, KnowLink, Known, Part, To, branch, pill, use_last};
use crate::plugin_dl_bv::{Names, NamesView, firms};
use crate::plugin_dl_gc::{Choosing, SheetBox, UnclearList, WorkBox, sheet};
use crate::plugin_dl_ve::{cad_way, layers, way};
use crate::plugin_kho::{BOX, BTN, NOTE, SMALL};
use crate::plugin_kho_bang::{Note, use_settled_text};
use crate::plugin_kho_don::{HEAD, PLAIN_TAG, TD, fault_tag, when_day};
use crate::plugin_kho_muc::thousands;
use crate::strings::t;

/// The collections: name in the store, title, what one row is, what its numbers are made from.
const SETS: [(&str, &str, &str, &str); 6] = [
    ("trang", "dl.s_page", "dl.s_page_row", "dl.s_page_from"),
    ("anh", "dl.s_photo", "dl.s_photo_row", "dl.s_photo_from"),
    ("chat", "dl.s_chat", "dl.s_chat_row", "dl.s_chat_from"),
    (NAMES, "dl.s_names", "dl.s_names_row", ""),
    ("hinh", "dl.s_cad", "dl.s_cad_row", "dl.s_cad_from"),
    ("mo_ta", "dl.s_order", "dl.s_order_row", "dl.s_order_from"),
];
/// Not a collection of vectors: the customers' files by the name of their drawing.
const NAMES: &str = "ban_ve";
/// Drawings are compared by their shape and their numbers too, which needs nobody outside.
pub(crate) const CAD: &str = "hinh";
/// Records in a list at a time, and pictures.
const LIST: u64 = 100;
const PICTURES: u64 = 60;
/// Pictures asked for in one run.
const AT_ONCE: usize = 12;
/// The largest file to search with.
const LARGEST: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Pictures,
    Points,
    Way,
    Rows,
    /// The plates whose work nobody knows yet.
    Unclear,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Vectors {
    set: Signal<&'static str>,
    kind: Signal<Kind>,
    typed: Signal<String>,
    find: Signal<String>,
    firm_typed: Signal<String>,
    firm: Signal<String>,
    material: Signal<String>,
    /// How many of the most alike.
    count: Signal<u64>,
    /// Pages with a shape, with words only, or all.
    pages: Signal<String>,
    /// The file searched with, and its bytes as base64.
    file: Signal<Option<(String, String)>>,
    file_said: Signal<Option<String>>,
    /// `None`: the first one.
    pick: Signal<Option<String>>,
    hub: Signal<Option<String>>,
    /// What the large points are.
    hang: Signal<String>,
    /// How alike two points are, in percent, to be joined.
    level: Signal<u32>,
    flat: Signal<bool>,
    /// How many of the newest are drawn; 0 is all.
    many: Signal<u32>,
    /// The large points have their names written.
    named: Signal<bool>,
    off: Signal<BTreeSet<usize>>,
    /// The layer of a drawing whose way is lit.
    layer: Signal<Option<usize>>,
    names: Names,
    work: Choosing,
}

fn sets() -> Value {
    ask(VECTOR, json!({ "hanh_dong": "bo" }))
}

/// The materials to choose from.
fn materials() -> Value {
    ask(
        TOOL,
        json!({ "hanh_dong": "doc", "bang": "vat_lieu", "loc": "", "tu": 0, "gioi_han": 200 }),
    )
}

pub(crate) fn picture(id: &str) -> Value {
    ask(VECTOR, json!({ "hanh_dong": "anh", "id": id }))
}

/// The questions for these pictures, a few more each time some have come.
pub(crate) fn next_pictures(ids: &[String], data: &Map<String, Value>) -> Vec<Value> {
    let mut waiting = 0;
    let mut all = vec![];
    for q in ids.iter().map(|id| picture(id)) {
        if q["khoa"].as_str().is_none_or(|k| !data.contains_key(k)) {
            waiting += 1;
        }
        if waiting > AT_ONCE {
            break;
        }
        all.push(q);
    }
    all
}

/// A collection without one vector, while making them is off. Drawings do without.
fn is_off(all: &Collections, set: &str) -> bool {
    let made = (all.bo.iter().find(|b| b.bo == set)).map_or(0, |b| b.co_vector);
    set != CAD && !all.bat && made == 0
}

impl Vectors {
    pub fn hook(settings: Option<Arc<SettingsStore>>) -> Vectors {
        let kept = use_hook(|| settings.map(|s| s.get()).unwrap_or_default());
        let mut s = Vectors {
            set: use_signal(|| SETS[0].0),
            kind: use_signal(|| Kind::Points),
            typed: use_signal(String::new),
            find: use_signal(String::new),
            firm_typed: use_signal(String::new),
            firm: use_signal(String::new),
            material: use_signal(String::new),
            count: use_signal(|| 5),
            pages: use_signal(String::new),
            file: use_signal(|| None),
            file_said: use_signal(|| None),
            pick: use_signal(|| None),
            hub: use_signal(|| None),
            hang: use_signal(|| "vat_lieu".to_owned()),
            level: use_signal(|| 80),
            flat: use_signal(|| false),
            many: use_signal(|| kept.map_points),
            named: use_signal(|| kept.map_names),
            off: use_signal(BTreeSet::new),
            layer: use_signal(|| None),
            names: Names::hook(),
            work: Choosing::hook(),
        };
        use_settled_text(
            s.typed,
            use_callback(move |now: String| {
                if *s.find.peek() != now {
                    if !now.is_empty() {
                        s.file.set(None);
                    }
                    s.find.set(now);
                    s.forget();
                }
            }),
        );
        use_settled_text(
            s.firm_typed,
            use_callback(move |now: String| {
                if *s.firm.peek() != now {
                    s.firm.set(now);
                    s.forget();
                }
            }),
        );
        s
    }

    fn forget(&mut self) {
        self.pick.set(None);
        self.hub.set(None);
        self.work.forget();
    }

    /// Shows one record; a search is over once something is chosen.
    fn choose(&mut self, id: String) {
        self.hub.set(None);
        self.typed.set(String::new());
        self.find.set(String::new());
        self.file.set(None);
        self.pick.set(Some(id));
    }

    fn open(&mut self, set: &'static str) {
        self.set.set(set);
        self.typed.set(String::new());
        self.find.set(String::new());
        self.file.set(None);
        self.off.write().clear();
        self.forget();
    }

    /// What was pressed for another plate does not count for the ones in the list.
    fn see_unclear(&mut self) {
        self.work.stop();
        self.kind.set(Kind::Unclear);
    }

    fn has_pages(self) -> bool {
        matches!((self.set)(), "trang" | "anh")
    }

    /// The way of seeing on the screen: only pages have pictures.
    fn seen(self) -> Kind {
        match (self.kind)() {
            Kind::Pictures if !self.has_pages() => Kind::Rows,
            Kind::Unclear if (self.set)() != CAD => Kind::Points,
            k => k,
        }
    }

    fn filters(self, action: &str) -> Value {
        // Words that describe a plate look for what is alike; only a code narrows the lists.
        let code = Some(self.find.read().trim().to_owned()).filter(|f| is_code(f));
        json!({ "hanh_dong": action, "bo": (self.set)(), "tim": code.unwrap_or_default(),
            "khach": self.firm.read().trim(), "vat_lieu": *self.material.read() })
    }

    fn points(self) -> Value {
        let mut a = self.filters("so-do");
        a["nguong"] = (f64::from((self.level)()) / 100.0).into();
        a["noi"] = (self.hang)().into();
        a["so"] = (self.many)().into();
        ask(VECTOR, a)
    }

    fn unclear(self) -> Value {
        let mut a = self.filters("chua-ro");
        if let Some(o) = a.as_object_mut() {
            o.remove("bo");
        }
        a["gioi_han"] = self.work.many().into();
        ask(ORDERS, a)
    }

    /// How many plates wait, from what is on the screen or was last.
    fn unclear_count(self, data: &Map<String, Value>, c: Option<&Cloud>) -> Option<u64> {
        let on_map = c.and_then(|c| Some(c.nhom.iter().find(|g| g.ten == UNCLEAR)?.so));
        on_map.or_else(|| Some(got::<Unclear>(data, &self.unclear())?.tong))
    }

    fn list(self) -> Value {
        let mut a = self.filters("ds");
        let kind = if self.has_pages() {
            (self.pages)()
        } else {
            String::new()
        };
        a["kieu"] = kind.into();
        a["tu"] = 0.into();
        a["gioi_han"] = if self.seen() == Kind::Pictures {
            PICTURES
        } else {
            LIST
        }
        .into();
        ask(VECTOR, a)
    }

    /// What is alike to the words or the file that was given.
    fn search(self) -> Option<Value> {
        if self.seen() == Kind::Unclear {
            return None;
        }
        let find = self.find.read().trim().to_owned();
        let mut a = json!({ "hanh_dong": "tim", "bo": (self.set)(), "so": (self.count)(),
            "khach": self.firm.read().trim(), "vat_lieu": *self.material.read() });
        if let Some((name, b64)) = &*self.file.read() {
            a["tep"] = json!({ "ten": name, "noi_dung_b64": b64 });
        } else if is_code(&find) {
            a["ma"] = find.into();
        } else if !find.is_empty() {
            a["mo_ta"] = find.into();
        } else {
            return None;
        }
        Some(ask(VECTOR, a))
    }

    fn alike(self, id: &str) -> Value {
        ask(
            VECTOR,
            json!({ "hanh_dong": "giong", "id": id, "so": (self.count)(), "khach": self.firm.read().trim(), "vat_lieu": *self.material.read() }),
        )
    }

    fn whole(id: &str) -> Value {
        ask(VECTOR, json!({ "hanh_dong": "xem", "id": id }))
    }

    /// The record on the right: the chosen one, else the first of what is on the screen.
    fn id(self, data: &Map<String, Value>) -> Option<String> {
        if self.seen() == Kind::Unclear {
            let all = got::<Unclear>(data, &self.unclear())?.tam;
            let on = (self.pick)().filter(|id| all.iter().any(|p| p.id == *id));
            return on.or_else(|| Some(all.first()?.id.clone()));
        }
        if let Some(id) = (self.pick)() {
            return Some(id);
        }
        if let Some(q) = self.search() {
            return Some(got::<Found>(data, &q)?.ket_qua.first()?.ban_ghi.id.clone());
        }
        if self.seen() == Kind::Points {
            let all = data.get(self.points()["khoa"].as_str()?)?;
            return all["diem"][0]["id"].as_str().map(str::to_owned);
        }
        Some(
            got::<Records>(data, &self.list())?
                .ban_ghi
                .first()?
                .id
                .clone(),
        )
    }

    fn results(self, data: &Map<String, Value>, id: Option<&String>) -> Option<Vec<Similar>> {
        let q = match self.search() {
            Some(q) => q,
            None => self.alike(id?),
        };
        Some(got::<Found>(data, &q)?.ket_qua)
    }

    pub fn wanted(self, data: &Map<String, Value>) -> Vec<Value> {
        if (self.set)() == NAMES {
            return [vec![sets()], self.names.wanted(data)].concat();
        }
        let mut all = vec![sets(), materials()];
        let Some(on) = got::<Collections>(data, &sets()) else {
            return all;
        };
        if is_off(&on, (self.set)()) {
            return all;
        }
        let seen = self.seen();
        // The count of those that wait stands beside the other views too; the map says it itself.
        if (self.set)() == CAD && matches!(seen, Kind::Way | Kind::Rows) {
            all.push(self.unclear());
        }
        match seen {
            Kind::Points => all.push(self.points()),
            Kind::Unclear => all.push(self.unclear()),
            Kind::Way if (self.pick)().is_some() => {}
            _ => all.push(self.list()),
        }
        all.extend(self.search());
        let id = self.id(data);
        if let Some(id) = &id {
            all.push(Self::whole(id));
            if seen == Kind::Unclear {
                all.push(sheet(id));
            }
            if self.search().is_none() {
                all.push(self.alike(id));
            }
        }
        if seen == Kind::Way {
            return all;
        }
        let mut shown: Vec<String> = vec![];
        let mut put = |r: &Record| {
            if r.anh && !shown.contains(&r.id) {
                shown.push(r.id.clone());
            }
        };
        if let Some(w) = (id.as_ref()).and_then(|id| got::<Whole>(data, &Self::whole(id))) {
            put(&w.ban_ghi);
        }
        for s in self.results(data, id.as_ref()).iter().flatten() {
            put(&s.ban_ghi);
        }
        if seen == Kind::Pictures {
            for r in got::<Records>(data, &self.list())
                .iter()
                .flat_map(|l| &l.ban_ghi)
            {
                put(r);
            }
        }
        if seen == Kind::Unclear {
            for p in got::<Unclear>(data, &self.unclear())
                .iter()
                .flat_map(|l| &l.tam)
            {
                if p.anh && !shown.contains(&p.id) {
                    shown.push(p.id.clone());
                }
            }
        }
        all.extend(next_pictures(&shown, data));
        all
    }
}

/// The small picture of a record; its place while it is on its way.
pub(crate) fn thumb(data: &Map<String, Value>, r: &Record) -> Element {
    if !r.anh {
        return rsx! {};
    }
    let label = format!("{} {}", r.loai, r.ten);
    match got::<Picture>(data, &picture(&r.id)).filter(|p| !p.b64.is_empty()) {
        Some(p) => rsx! { img { class: "kd-tn", alt: label, src: "data:{p.mime};base64,{p.b64}" } },
        None => rsx! { span { class: "kd-tn kd-cho", role: "img", "aria-label": label } },
    }
}

fn name_of(r: &Record) -> String {
    if r.ten.is_empty() {
        r.ma.clone()
    } else {
        r.ten.clone()
    }
}

/// Where a record is opened: a piece of chat at its message.
fn target(r: &Record) -> To {
    match r.stt.filter(|_| r.bo == "chat") {
        Some(stt) => To::Message(r.id_don.clone(), stt),
        None => To::Order(r.id_don.clone()),
    }
}

/// Asks for a picture or a PDF and keeps it for the search.
async fn pick_file(mut state: Vectors) {
    let picked = rfd::AsyncFileDialog::new()
        .set_title(t("dl.by_picture"))
        .add_filter(
            t("dl.pictures_pdf"),
            &["png", "jpg", "jpeg", "gif", "webp", "bmp", "pdf"],
        )
        .pick_file()
        .await;
    let Some(f) = picked else { return };
    state.file_said.set(None);
    let size = std::fs::metadata(f.path()).map_or(0, |m| m.len());
    if size > LARGEST {
        return state.file_said.set(Some(t("dl.file_large").to_owned()));
    }
    let bytes = f.read().await;
    if bytes.is_empty() {
        return state.file_said.set(Some(t("dl.file_empty").to_owned()));
    }
    if !state.has_pages() {
        state.open("trang");
    }
    state.kind.set(Kind::Pictures);
    state.typed.set(String::new());
    state.find.set(String::new());
    state.forget();
    state
        .file
        .set(Some((f.file_name(), ahw_core::files::base64(&bytes))));
}

#[component]
pub(crate) fn VectorsView(state: Vectors, part: Part) -> Element {
    let mut state = state;
    let settled = part.talk.settled;
    let data = part.talk.data.read();
    let on = got::<Collections>(&data, &sets());
    let set = (state.set)();
    let about = SETS.iter().find(|s| s.0 == set).unwrap_or(&SETS[0]);
    let cloud = use_last(use_cloud(&data, &state.points()).map(|c| (set, c)))
        .filter(|c| c.0 == set)
        .map(|c| c.1);
    let settings = try_use_context::<Arc<SettingsStore>>();
    let keep = use_callback(move |()| {
        let (map_points, map_names) = (*state.many.peek(), *state.named.peek());
        let change = |s: &mut Settings| {
            s.map_points = map_points;
            s.map_names = map_names;
        };
        if let Some(Err(e)) = settings.as_ref().map(|s| s.update(change)) {
            eprintln!("settings.json: {e}");
        }
    });
    let Some(on) = on else {
        return rsx! {
            if settled {
                Note { words: t("kho.ask_failed"), on_retry: part.talk.again }
            } else {
                Note { words: t("plugintab.loading"), loading: true }
            }
        };
    };
    let off = is_off(&on, set);
    let seen = state.seen();
    let open = use_callback(move |set: &'static str| state.open(set));
    let count = |s: &str| {
        if s == NAMES {
            return state.names.count(&data);
        }
        let one = on.bo.iter().find(|b: &&Collection| b.bo == s);
        Some(one.filter(|_| !is_off(&on, s)).map_or(0, |b| b.so))
    };
    let groups = cloud.as_ref().filter(|_| !off && seen == Kind::Points);
    let nav = rsx! {
        nav { class: "kt-nav", "aria-label": t("dl.collections"), "data-role": "dl-bo",
            h4 { class: "kd-nhom", {t("dl.collections")} " " code { "collection" } }
            for (key, title, holds, _) in SETS {
                {branch(GREEN, t(title), count(key), set == key, None, Some(t(holds).to_owned()), Callback::new(move |()| open.call(key)))}
            }
            if set == NAMES {
                {firms(state.names, &data)}
            }
            if let Some(c) = groups {
                {clusters(state, c)}
            }
        }
    };
    if set == NAMES {
        return rsx! {
            div { class: "kt-b3 kd-vt",
                {nav}
                NamesView { state: state.names, part }
            }
        };
    }
    let structure = rsx! {
        dl { class: "kd-dl",
            dt { {t("dl.d_holds")} }
            dd { {t(about.2)} }
            dt { {t("dl.d_from")} }
            dd { {t(about.3)} }
            dt { {t("dl.d_each")} }
            dd { {t("dl.numbers_768")} }
            dt { {t("dl.d_compare")} }
            dd { {t("dl.cosine")} }
            dt { {t("dl.d_kept")} }
            dd { {t("dl.in_table")} " "
                button { class: "kt-lien", r#type: "button", onclick: move |_| part.go.call(To::Table("vector".into())), "vector" }
            }
            dt { {t("dl.d_updated")} }
            dd { {t("dl.when_updated")} }
        }
    };
    if off {
        return rsx! {
            div { class: "kt-b3 kd-vt",
                {nav}
                div { class: "kd-giua",
                    div { class: "kd-loi", "data-role": "dl-chua-bat",
                        h3 { class: "text-[17px] font-semibold", {t("dl.no_vector")} }
                        p { class: "text-[var(--text-muted)]", {if on.ly_do.is_empty() { t("dl.no_vector_why").to_owned() } else { on.ly_do.clone() }} }
                        p { class: "text-[var(--text-muted)]", {t("dl.cad_still")} }
                    }
                }
                aside { class: "kd-ben",
                    h4 { class: "font-semibold", {t("dl.structure")} }
                    {structure}
                }
            }
        };
    }
    let id = state.id(&data);
    let whole = (id.as_ref()).and_then(|id| got::<Whole>(&data, &Vectors::whole(id)));
    let results = state.results(&data, id.as_ref());
    let kinds = [
        (Kind::Pictures, "dl.v_pictures"),
        (Kind::Points, "dl.v_points"),
        (Kind::Way, "dl.v_way"),
        (Kind::Rows, "dl.v_rows"),
    ];
    let views = rsx! {
        div { class: "kd-phan", role: "group", "aria-label": t("dl.how_to_see"),
            for (k, name) in kinds.into_iter().filter(|k| k.0 != Kind::Pictures || state.has_pages()) {
                {pill(name, seen == k, Callback::new(move |()| state.kind.set(k)))}
            }
            if let Some(n) = state.unclear_count(&data, groups.map(|c| &**c)).filter(|_| set == CAD) {
                button { r#type: "button", "data-role": "dl-muc-chua-ro", "aria-pressed": (seen == Kind::Unclear).to_string(), onclick: move |_| state.see_unclear(),
                    {t("dl.v_unclear")} " · {thousands(n)}"
                }
            }
        }
    };
    if seen == Kind::Way {
        return rsx! {
            div { class: "kt-b3 kd-hai",
                {nav}
                div { class: "kd-giua",
                    div { class: "flex shrink-0 flex-wrap items-center gap-2",
                        {views}
                        span { class: "kd-cg ml-auto",
                            if set == CAD {
                                span { i { style: "--c: var(--accent-c)" } {t("dl.l_outside")} }
                            }
                            span { i { class: "kd-vach" } {t("dl.l_numbers")} }
                            span { i { class: "kd-vach kd-dut" } {t("dl.l_real")} }
                        }
                    }
                    div { class: "kd-cuon",
                        if let Some(w) = whole {
                            div { class: "kd-bang p-3.5",
                                if set == CAD {
                                    {cad_way(results.as_ref().and_then(|r| r.first()), on.bat, state.layer)}
                                } else {
                                    {way(set, &w, results.as_ref().and_then(|r| r.first()))}
                                }
                            }
                            if set == CAD {
                                {layers(state.layer)}
                            }
                            p { class: "pt-3 text-[var(--text-muted)]",
                                {t("dl.drawn_for")} " {name_of(&w.ban_ghi)}"
                                if let Some(first) = results.as_ref().and_then(|r| r.first()) {
                                    ", " {t("dl.against")} " {name_of(&first.ban_ghi)}"
                                }
                                ". " {t("dl.choose_other")}
                            }
                        } else if settled {
                            p { class: "kd-trong", {t("dl.no_record")} }
                        } else {
                            Note { words: t("plugintab.loading"), loading: true }
                        }
                    }
                }
            }
        };
    }
    let names: Vec<String> = got::<TablePage>(&data, &materials()).map_or(vec![], |p| {
        let at = p.cot.iter().position(|c| c.cot == "ten");
        let mut all: Vec<String> = (p.dong.iter())
            .filter_map(|r| Some(text(r.get(at?)?)))
            .collect();
        all.sort();
        all
    });
    let list = got::<Records>(&data, &state.list());
    let bar = rsx! {
        div { class: "flex shrink-0 flex-wrap items-center gap-2",
            div { class: "min-w-0 flex-[1_1_130px]",
                input {
                    class: BOX,
                    r#type: "search",
                    "data-role": "dl-tim-giong",
                    "aria-label": t("dl.alike_find"),
                    placeholder: t("dl.alike_hint"),
                    value: (state.typed)(),
                    oninput: move |e| state.typed.set(e.value()),
                }
            }
            button { class: BTN, r#type: "button", "data-role": "dl-tim-anh", onclick: move |_| { spawn(pick_file(state)); }, {t("dl.by_picture")} }
            div { class: "w-[90px]",
                input {
                    class: BOX,
                    "data-role": "dl-loc-cong-ty",
                    "aria-label": t("dl.filter_firm"),
                    placeholder: t("kho.c_company"),
                    value: (state.firm_typed)(),
                    oninput: move |e| state.firm_typed.set(e.value()),
                }
            }
            select {
                class: format!("{BOX} kd-chon"),
                "aria-label": t("dl.filter_material"),
                onchange: move |e| {
                    state.material.set(e.value());
                    state.forget();
                },
                option { value: "", selected: state.material.read().is_empty(), {t("dl.any_material")} }
                for m in names {
                    option { key: "{m}", value: m.clone(), selected: *state.material.read() == m, {m.clone()} }
                }
            }
        }
        div { class: "flex shrink-0 flex-wrap items-center gap-2",
            {views}
            if state.has_pages() && seen != Kind::Points {
                select {
                    class: format!("{BOX} kd-chon"),
                    "aria-label": t("dl.filter_page"),
                    onchange: move |e| {
                        state.pages.set(e.value());
                        state.forget();
                    },
                    for (v, name) in [("", "dl.any_page"), ("hinh", "dl.page_shape"), ("chu", "dl.page_words")] {
                        option { value: v, selected: *state.pages.read() == v, {t(name)} }
                    }
                }
            }
            if seen == Kind::Points {
                select {
                    class: format!("{BOX} kd-chon"),
                    "aria-label": t("dl.hang_on"),
                    "data-role": "dl-noi-theo",
                    onchange: move |e| {
                        state.hang.set(e.value());
                        state.hub.set(None);
                    },
                    for (v, name) in [("vat_lieu", "dl.by_material"), ("khach", "dl.by_company"), ("khong", "dl.by_likeness")] {
                        option { value: v, selected: *state.hang.read() == v, {t(name)} }
                    }
                }
                select {
                    class: format!("{BOX} kd-chon"),
                    "aria-label": t("dl.map_many"),
                    "data-role": "dl-bao-nhieu",
                    onchange: move |e| {
                        state.many.set(e.value().parse().unwrap_or_default());
                        state.forget();
                        keep.call(());
                    },
                    for n in MAP_POINTS {
                        option { value: "{n}", selected: (state.many)() == n,
                            {t("dl.map_many")} ": "
                            if n == 0 { {t("dl.many_all")} } else { "{thousands(n.into())} " {t("dl.newest")} }
                        }
                    }
                }
                if (state.many)() != 0 {
                    label { class: "flex items-center gap-2 text-[var(--text-muted)]",
                        {t("dl.alike_from")}
                        input {
                            r#type: "range",
                            min: "60",
                            max: "95",
                            step: "5",
                            class: "w-[90px] accent-[var(--accent-c)]",
                            value: "{state.level}",
                            onchange: move |e| state.level.set(e.value().parse().unwrap_or(80)),
                        }
                        b { class: "tabular-nums", "{state.level}%" }
                    }
                }
                span { class: "kd-cg ml-auto",
                    span { i { style: "--c: var(--accent-c)" } {t("dl.l_chosen")} }
                    if *state.hang.read() != "khong" {
                        span { i { style: "--c: var(--text)" } {t(if *state.hang.read() == "khach" { "kho.c_company" } else { "kho.c_material" })} }
                    }
                    if (state.many)() == 0 {
                        span { {t("dl.near_is_alike")} }
                    } else {
                        span { i { class: "kd-vach" } {t("dl.l_true")} }
                        span { i { class: "kd-vach kd-dut" } {t("dl.l_alike")} }
                    }
                }
            }
        }
        if let Some((name, _)) = (state.file)() {
            div { class: "kd-chu flex flex-wrap items-center gap-2", "data-role": "dl-dang-tim-anh",
                span { {t("dl.by_picture_now")} " {name}. " {t("dl.by_picture_kept")} }
                button {
                    class: format!("{SMALL} ml-auto"),
                    r#type: "button",
                    onclick: move |_| {
                        state.file.set(None);
                        state.forget();
                    },
                    {t("dl.stop_search")}
                }
            }
        }
        if let Some(why) = (state.file_said)() {
            p { class: "text-[var(--err)]", role: "alert", {why} }
        }
    };
    let pick = use_callback(move |id: String| state.choose(id));
    let look_at = use_callback(move |id: String| state.pick.set(Some(id)));
    let middle = match seen {
        Kind::Unclear => match got::<Unclear>(&data, &state.unclear()) {
            Some(list) => rsx! {
                UnclearList { list, seen: id.clone(), pick: look_at, state: state.work, part }
            },
            None if settled => {
                rsx! { Note { words: t("kho.ask_failed"), on_retry: part.talk.again } }
            }
            None => rsx! { Note { words: t("plugintab.loading"), loading: true } },
        },
        Kind::Points => match cloud {
            Some(c) if c.diem.is_empty() => {
                rsx! { p { class: "kd-trong", {t("dl.no_record")} } }
            }
            Some(c) => {
                let kinds = c.nhom.iter().filter(|g| g.so > 0).count();
                let full = (state.many)() == 0;
                let points = format!("{} {}", thousands(c.points() as u64), t("dl.points_word"));
                let lines = format!("{} {}", thousands(c.lines() as u64), t("dl.lines_word"));
                let kinds = format!("{kinds} {}", t("dl.groups_word"));
                let count = if full {
                    vec![points, kinds]
                } else {
                    vec![points, lines, kinds]
                };
                let count = count.join(" · ");
                // What is most alike to the chosen one, to join it with on the whole map.
                let near: Vec<&str> = (results.iter().flatten())
                    .filter(|_| full)
                    .map(|s| s.ban_ghi.id.as_str())
                    .collect();
                let look = json!({ "id": id.clone().unwrap_or_default(), "hub": (state.hub)(), "color": true, "off": (state.off)(), "near": near, "names": (state.named)() });
                let names = match state.hang.read().as_str() {
                    "vat_lieu" => Some("dl.names_material"),
                    "khach" => Some("dl.names_company"),
                    _ => None,
                };
                let cut = c.tong > c.diem.len() as u64;
                let (total, shown) = (thousands(c.tong), thousands(c.diem.len() as u64));
                rsx! {
                    Points {
                        cloud: c,
                        flat: state.flat,
                        full,
                        look,
                        pick,
                        hub: Callback::new(move |h| state.hub.set(Some(h))),
                        names,
                        on_names: move |()| {
                            state.named.toggle();
                            keep.call(());
                        },
                    }
                    p { class: "shrink-0 tabular-nums text-[var(--text-muted)]", "data-role": "dl-so-diem",
                        {count}
                        if cut {
                            " · {total} " {t("dl.records_word")} ", " {t("dl.drawn")} " {shown} " {t("dl.newest")}
                        }
                        ". " {t(if on.bat { "dl.order_768" } else { "dl.order_shape" })}
                    }
                }
            }
            None if settled => {
                rsx! { Note { words: t("kho.ask_failed"), on_retry: part.talk.again } }
            }
            None => rsx! { Note { words: t("plugintab.loading"), loading: true } },
        },
        _ => match list {
            Some(l) if l.ban_ghi.is_empty() => {
                rsx! { p { class: "kd-trong", {t("dl.no_record")} } }
            }
            Some(l) if seen == Kind::Pictures => rsx! {
                div { class: "kd-luoi", "data-role": "dl-luoi",
                    for r in l.ban_ghi.iter() {
                        button {
                            key: "{r.id}",
                            r#type: "button",
                            "aria-current": (id.as_ref() == Some(&r.id)).then_some("true"),
                            onclick: {
                                let id = r.id.clone();
                                move |_| pick.call(id.clone())
                            },
                            {thumb(&data, r)}
                            b { {r.ma.clone()} }
                            span { class: NOTE,
                                {r.loai.clone()}
                                if !r.so.is_null() {
                                    ", " {t("dl.page_word")} " {text(&r.so)}"
                                }
                            }
                        }
                    }
                }
                p { class: "shrink-0 text-[var(--text-muted)]", {shown_of(l.tong, l.ban_ghi.len(), if set == "anh" { "dl.pictures_word" } else { "dl.pages_word" })} }
            },
            Some(l) => rsx! {
                {record_rows(&l, id.as_ref(), pick)}
                p { class: "shrink-0 text-[var(--text-muted)]", {shown_of(l.tong, l.ban_ghi.len(), "dl.records_word")} }
            },
            None if settled => {
                rsx! { Note { words: t("kho.ask_failed"), on_retry: part.talk.again } }
            }
            None => rsx! { Note { words: t("plugintab.loading"), loading: true } },
        },
    };
    let hub = (state.hub)().filter(|_| seen == Kind::Points);
    let side = rsx! {
        aside { class: "kd-ben", "aria-label": t("dl.record"),
            if let Some(h) = hub {
                HubBox { name: h, state, part }
            }
            if let Some(w) = whole {
                {record(&data, &w, results, state, part, settled)}
            } else if id.is_some() && !settled {
                p { class: "kd-trong", role: "status", {t("plugintab.loading")} }
            }
            h4 { class: "mt-4 font-semibold", {t("dl.this_set")} }
            {structure}
        }
    };
    rsx! {
        div { class: if seen == Kind::Unclear { "kt-b3 kd-vt kd-vt-goc" } else { "kt-b3 kd-vt" },
            {nav}
            div { class: "kd-giua", {bar} {middle} }
            {side}
        }
    }
}

fn shown_of(total: u64, shown: usize, what: &'static str) -> String {
    let all = format!("{} {}", thousands(total), t(what));
    if total > shown as u64 {
        format!("{all}, {} {shown} {}", t("dl.showing"), t("dl.newest"))
    } else {
        all
    }
}

/// The groups the machine made, to show or to hide.
fn clusters(mut state: Vectors, c: &Cloud) -> Element {
    let off = (state.off)();
    let all = c.nhom.len();
    let title = match c.nhom_theo.as_str() {
        "gia_cong" => "dl.by_work",
        "khach" => "kho.c_company",
        _ => "dl.clusters",
    };
    let (unclear, shown): (Vec<_>, Vec<_>) = (c.nhom.iter().enumerate())
        .filter(|g| g.1.so > 0)
        .partition(|g| g.1.ten == UNCLEAR);
    // The kind of work is said once, above the first group of it.
    let first =
        |n: usize| !shown[n].1.ho.is_empty() && (n == 0 || shown[n - 1].1.ho != shown[n].1.ho);
    rsx! {
        div { class: "kd-nhs", role: "group", "aria-label": t(title), "data-role": "dl-nhom",
            h4 { class: "kd-nhom", {t(title)} }
            for (i, g) in unclear {
                button { class: "kd-gc-mo", r#type: "button", "data-role": "dl-nhom-chua-ro", onclick: move |_| state.see_unclear(),
                    i { style: "--c: var({dye(c, i)})" }
                    span { {g.ten.clone()} }
                    span { class: "kt-so", {thousands(g.so)} }
                }
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: off.is_empty(),
                    onchange: move |e| state.off.set(if e.checked() { BTreeSet::new() } else { (0..all).collect() }),
                }
                b { {t("dl.everything")} }
            }
            for (n, (i, g)) in shown.iter().copied().enumerate() {
                Fragment { key: "{i}",
                    if first(n) {
                        p { class: "kd-ho", {g.ho.clone()} }
                    }
                    label {
                        input {
                            r#type: "checkbox",
                            checked: !off.contains(&i),
                            onchange: move |e| {
                                if e.checked() {
                                    state.off.write().remove(&i);
                                } else {
                                    state.off.write().insert(i);
                                }
                            },
                        }
                        i { style: "--c: var({dye(c, i)})" }
                        span { {g.ten.clone()} }
                        span { class: "kt-so", {thousands(g.so)} }
                    }
                }
            }
        }
    }
}

/// The colour of a group: a kind of work has its own, which stays when the filter changes.
fn dye(c: &Cloud, i: usize) -> String {
    match c.nhom_theo.as_str() {
        "gia_cong" => format!("--kd-p{i}"),
        _ if i < 16 => format!("--kd-g{i}"),
        _ => "--text-muted".to_owned(),
    }
}

/// The map, read out of the answer once: with all records it is some megabytes, and this screen is made
/// anew at each click.
fn use_cloud(data: &Map<String, Value>, q: &Value) -> Option<Arc<Cloud>> {
    let mut kept = use_hook(|| CopyValue::new(None::<(Value, Arc<Cloud>)>));
    let raw = data.get(q["khoa"].as_str()?)?;
    let all = raw["diem"].as_array()?;
    // Another answer has another length, or other records at its ends.
    let mark = json!([
        q["khoa"],
        raw["tong"],
        raw["nhom"],
        all.len(),
        all.first(),
        all.last()
    ]);
    if let Some((of, c)) = &*kept.peek()
        && *of == mark
    {
        return Some(c.clone());
    }
    let c = Arc::new(got::<Cloud>(data, q)?);
    kept.set(Some((mark, c.clone())));
    Some(c)
}

const DRAW: &str = include_str!("../assets/kho_du_lieu.js");

/// The map: the script draws it and says what was clicked.
#[component]
pub(crate) fn Points(
    cloud: Arc<Cloud>,
    flat: Signal<bool>,
    /// All records: the store says where each stands, and only the chosen one is joined.
    full: bool,
    /// What is chosen and how it is coloured, as the script takes it.
    look: Value,
    pick: Callback<String>,
    hub: Callback<String>,
    /// What the button that hides the names of the large points is called; `None`: no such button.
    names: Option<&'static str>,
    #[props(default)] on_names: EventHandler<()>,
) -> Element {
    let mut is_flat = flat;
    let mut tool: Signal<Option<Eval>> = use_signal(|| None);
    let flat = is_flat();
    let named = look["names"] != false;
    let label = format!(
        "{} {} {}, {} {}. {}",
        t("dl.map_of"),
        cloud.points(),
        t("dl.points_word"),
        cloud.lines(),
        t("dl.lines_word"),
        t("dl.map_keys")
    );
    let send = move |what: Value| {
        if let Some(ev) = *tool.peek() {
            let _ = ev.send(what);
        }
    };
    let ready = tool.read().is_some();
    use_effect(use_reactive!(|(cloud, flat, full, ready)| {
        if ready {
            send(json!({ "map": drawn(&cloud), "flat": flat, "full": full }));
        }
    }));
    use_effect(use_reactive!(|(look, ready)| {
        if ready {
            send(json!({ "state": look }));
        }
    }));
    let start = move |_| {
        let mut ev = document::eval(DRAW);
        tool.set(Some(ev));
        spawn(async move {
            while let Ok(v) = ev.recv::<Value>().await {
                if let Some(h) = v["hub"].as_str() {
                    hub.call(h.to_owned());
                } else if let Some(id) = v["id"].as_str() {
                    pick.call(id.to_owned());
                }
            }
        });
    };
    rsx! {
        div { class: "kd-map",
            canvas { id: "kd-ve", tabindex: "0", role: "img", "aria-label": label, "data-role": "dl-so-do", onmounted: start }
            div { class: "kd-goi", hidden: true }
            div { class: "kd-mn",
                button { class: BTN, r#type: "button", "data-role": "dl-3d", "aria-pressed": (!flat).to_string(), onclick: move |_| is_flat.toggle(), "3D" }
                if let Some(name) = names {
                    button { class: BTN, r#type: "button", "data-role": "dl-ten-lon", "aria-pressed": named.to_string(), onclick: move |_| on_names.call(()), {t(name)} }
                }
                button { class: BTN, r#type: "button", "aria-label": t("dl.zoom_in"), onclick: move |_| send(json!({ "press": "+" })), "+" }
                button { class: BTN, r#type: "button", "aria-label": t("dl.zoom_out"), onclick: move |_| send(json!({ "press": "-" })), "−" }
                button { class: BTN, r#type: "button", onclick: move |_| send(json!({ "press": "0" })), {t("dl.zoom_home")} }
            }
        }
    }
}

/// The map as the script takes it: groups by their number, -1 for none.
fn drawn(c: &Cloud) -> Value {
    let points: Vec<Value> = (c.diem.iter())
        .map(|p| json!({ "id": p.id, "ten": p.ten, "g": c.group(p).map_or(-1, |g| g as i64), "noi": p.noi, "co": p.co, "o": p.o }))
        .collect();
    let lines: Vec<Value> = (c.canh.iter())
        .map(|e| json!({ "a": e.a, "b": e.b, "loai": e.loai }))
        .collect();
    let names: Vec<&str> = c.nhom.iter().map(|g| g.ten.as_str()).collect();
    let dyes: Vec<String> = (0..names.len()).map(|i| dye(c, i)).collect();
    json!({ "diem": points, "canh": lines, "nhom": names, "mau": dyes })
}

/// A large point: how many hang on it, by group.
#[component]
fn HubBox(name: String, state: Vectors, part: Part) -> Element {
    let links = try_use_context::<KnowLink>();
    let cloud = got::<Cloud>(&part.talk.data.read(), &state.points()).unwrap_or_default();
    let firm = *state.hang.read() == "khach";
    let (count, groups) = cloud.hangs_on(&name);
    let to = if firm {
        Known::Firm(name.clone())
    } else {
        Known::Material(name.clone())
    };
    rsx! {
        div { class: "mb-4 flex flex-col gap-2 border-b border-[var(--border-c)] pb-4", "data-role": "dl-diem-lon",
            div { class: "flex flex-wrap items-center gap-2",
                h3 { class: "mr-auto text-[17px] font-semibold", {name} }
                if let Some(KnowLink(go)) = links {
                    button { class: BTN, r#type: "button", onclick: move |_| go.call(to.clone()), {t("kho.open_known")} }
                }
            }
            p { class: "text-[var(--text-muted)]", {t(if firm { "kho.c_company" } else { "kho.c_material" })} ", " {t("dl.joined_with")} " {count} " {t("dl.points_word")} }
            div { class: "flex flex-wrap gap-1.5",
                for (g, n) in groups {
                    span { key: "{g}", class: PLAIN_TAG, "{g}: {n}" }
                }
            }
        }
    }
}

fn record_rows(l: &Records, id: Option<&String>, pick: Callback<String>) -> Element {
    let heads = [
        ("dl.f_id", "id"),
        ("dl.f_document", "document"),
        ("dl.f_metadata", "metadata"),
        ("dl.f_embedding", "embedding"),
    ];
    rsx! {
        div { class: "kd-bang kd-cuon",
            table { class: "w-full border-collapse", "data-role": "dl-ban-ghi",
                thead {
                    tr {
                        for (name, code) in heads {
                            th { class: HEAD, scope: "col", {t(name)} code { class: "block", {code} } }
                        }
                    }
                }
                tbody {
                    for r in l.ban_ghi.iter() {
                        tr {
                            key: "{r.id}",
                            class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                            "aria-current": (id == Some(&r.id)).then_some("true"),
                            onclick: {
                                let id = r.id.clone();
                                move |_| pick.call(id.clone())
                            },
                            td { class: format!("{TD} whitespace-nowrap"), button { class: "kt-lien", r#type: "button", {r.id.clone()} } }
                            td { class: format!("{TD} kd-dai"), title: r.document.clone(), {r.document.clone()} }
                            td { class: format!("{TD} kd-dai"), {[&r.khach, if r.loai.is_empty() { &r.vat_lieu } else { &r.loai }].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ")} }
                            td { class: TD, code { {t(if r.co_vector { "dl.numbers_768" } else { "dl.not_yet" })} } }
                        }
                    }
                }
            }
        }
    }
}

/// Numbers of a vector as they are shown: `-0.0123, 0.0456`.
fn first_numbers(v: &[f64]) -> String {
    let all: Vec<String> = v.iter().take(8).map(|n| format!("{n:.4}")).collect();
    all.join(", ")
}

fn record(
    data: &Map<String, Value>,
    w: &Whole,
    results: Option<Vec<Similar>>,
    mut state: Vectors,
    part: Part,
    settled: bool,
) -> Element {
    let r = &w.ban_ghi;
    let to = target(r);
    let searched = state.search().is_some();
    let facts = [
        ("kho.c_company", r.khach.clone()),
        ("dl.kind_word", r.loai.clone()),
        ("kho.c_material", r.vat_lieu.clone()),
        ("kho.c_t", measure(&r.do_day)),
        ("dl.size_word", flat_size(r)),
        ("kho.c_done", when_day(&r.ngay)),
    ];
    rsx! {
        div { class: "flex flex-wrap items-center gap-2",
            h3 { class: "mr-auto break-words text-[17px] font-semibold", {name_of(r)} }
            button { class: BTN, r#type: "button", "data-role": "dl-mo-don", onclick: move |_| part.go.call(to.clone()), {t("dl.open_order")} }
        }
        if state.seen() == Kind::Unclear {
            SheetBox { key: "{r.id}", id: r.id.clone(), part }
        }
        if r.anh {
            div { class: "mt-2.5", {thumb(data, r)} }
            p { class: "mt-2 break-words",
                if !r.loai.is_empty() {
                    span { class: PLAIN_TAG, {r.loai.clone()} }
                    " "
                }
                {r.document.clone()}
                if r.document_nguon == "ai" {
                    span { class: NOTE, " " {t("dl.read_by_ai")} }
                }
            }
        }
        if let Some(work) = w.gia_cong.clone() {
            WorkBox { work, id: r.id.clone(), order: r.id_don.clone(), name: r.ten.clone(), asked: state.seen() == Kind::Unclear, state: state.work, part }
        }
        div { class: "mt-3.5 flex items-center justify-between gap-2",
            h4 { class: "font-semibold", {t(if searched { "dl.most_alike_search" } else { "dl.most_alike" })} }
            select {
                class: format!("{BOX} kd-chon"),
                "aria-label": t("dl.how_many"),
                onchange: move |e| state.count.set(e.value().parse().unwrap_or(5)),
                for n in [5u64, 10, 20] {
                    option { value: "{n}", selected: (state.count)() == n, "{n} " {t("dl.results_word")} }
                }
            }
        }
        div { class: "kd-bang",
            table { class: "w-full border-collapse", "data-role": "dl-giong",
                tbody {
                    match results {
                        Some(all) if all.is_empty() => rsx! { tr { td { class: format!("{TD} text-[var(--text-muted)]"), {t("dl.no_record")} } } },
                        Some(all) => rsx! {
                            for s in all {
                                tr {
                                    key: "{s.ban_ghi.id}",
                                    class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                                    onclick: {
                                        let id = s.ban_ghi.id.clone();
                                        move |_| state.choose(id.clone())
                                    },
                                    if s.ban_ghi.anh {
                                        td { class: format!("{TD} w-[76px]"), {thumb(data, &s.ban_ghi)} }
                                    }
                                    td { class: TD, colspan: if s.ban_ghi.anh { "1" } else { "2" },
                                        button { class: "kt-lien break-all", r#type: "button", {name_of(&s.ban_ghi)} }
                                        {fault_tag(s.tung_loi)}
                                        div { class: "text-[var(--text-muted)]", {s.ban_ghi.khach.clone()} }
                                        div { class: NOTE, {s.why(&r.do_day)} }
                                    }
                                    td { class: format!("{TD} kd-phai"), b { "{s.percent()}%" } }
                                }
                            }
                        },
                        None => rsx! { tr { td { class: format!("{TD} text-[var(--text-muted)]"), {t(if settled { "kho.ask_failed" } else { "plugintab.loading" })} } } },
                    }
                }
            }
        }
        h4 { class: "mt-4 font-semibold", {t("dl.record")} }
        dl { class: "kd-dl",
            dt { {t("dl.f_id")} code { class: "block", "id" } }
            dd { {r.id.clone()} }
            dt { {t("dl.f_document")} code { class: "block", "document" } }
            dd { class: "whitespace-pre-line", {if r.document.is_empty() { t("dl.blank").to_owned() } else { r.document.clone() }} }
            dt { {t("dl.f_metadata")} code { class: "block", "metadata" } }
            dd {
                for (name, words) in facts.into_iter().filter(|f| !f.1.is_empty()) {
                    div { key: "{name}", {t(name)} ": {words}" }
                }
            }
            if let Some(c) = &w.cad {
                dt { {t("dl.from_drawing")} code { class: "block", "cad" } }
                dd { {cad_lines(c)} }
            }
            dt { {t("dl.f_embedding")} code { class: "block", "embedding" } }
            dd {
                code {
                    if w.vec.is_empty() {
                        {t("dl.not_yet")}
                    } else {
                        "{first_numbers(&w.vec)}, … (" {t("dl.numbers_768")} ")"
                    }
                }
            }
            if !w.hinh_hoc.is_empty() {
                dt { {t("dl.f_shape")} code { class: "block", "hinh_hoc" } }
                dd { code { "{first_numbers(&w.hinh_hoc)}, …" } }
            }
        }
    }
}

fn flat_size(r: &Record) -> String {
    if r.dai.is_null() || r.rong.is_null() {
        String::new()
    } else {
        format!("{} × {}", measure(&r.dai), measure(&r.rong))
    }
}

/// What the machine read from a drawing; it says so where it does not know.
fn cad_lines(c: &Cad) -> Element {
    let some = |v: &Value| Some(words_of(v)).filter(|s| !s.is_empty());
    let unknown = || t("dl.unknown").to_owned();
    let bends = if c.be_ro.as_bool() == Some(false) {
        unknown()
    } else {
        some(&c.so_be).unwrap_or_else(unknown)
    };
    let all = [
        ("dl.cad_holes", Some(some(&c.so_lo).unwrap_or_else(unknown))),
        ("dl.cad_hole_sizes", some(&c.lo)),
        ("dl.cad_bends", Some(bends)),
        ("dl.cad_bend_lines", some(&c.be)),
        ("dl.cad_measures", some(&c.kich)),
        ("dl.cad_unknown", some(&c.khong_ro)),
    ];
    rsx! {
        for (name, words) in all {
            if let Some(words) = words {
                div { key: "{name}", {t(name)} ": {words}" }
            }
        }
    }
}

/// Lists and objects as words: `Ø5 × 2; Ø8`.
fn words_of(v: &Value) -> String {
    match v {
        Value::Array(all) => {
            let all: Vec<String> = all.iter().map(words_of).filter(|s| !s.is_empty()).collect();
            all.join("; ")
        }
        Value::Object(o) => {
            let all: Vec<String> = (o.iter())
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| format!("{k} {}", words_of(v)))
                .collect();
            all.join(", ")
        }
        Value::Number(_) => measure(v),
        Value::Bool(b) => t(if *b { "dl.yes" } else { "dl.no" }).to_owned(),
        other => text(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_asked_a_few_at_a_time() {
        let ids: Vec<String> = (0..30).map(|i| format!("D-{i}")).collect();
        let mut data = Map::new();
        assert_eq!(next_pictures(&ids, &data).len(), AT_ONCE);
        for q in next_pictures(&ids, &data) {
            data.insert(q["khoa"].as_str().unwrap().into(), json!({}));
        }
        assert_eq!(next_pictures(&ids, &data).len(), 2 * AT_ONCE);
    }

    /// Without vectors a collection has nothing to show, but drawings are compared by shape.
    #[test]
    fn only_drawings_work_while_vectors_are_off() {
        let all = |bat: bool, made: u64| Collections {
            bat,
            bo: vec![Collection {
                bo: "trang".into(),
                so: 9,
                co_vector: made,
            }],
            ..Collections::default()
        };
        assert!(is_off(&all(false, 0), "trang"));
        assert!(!is_off(&all(false, 3), "trang"));
        assert!(!is_off(&all(true, 0), "trang"));
        assert!(!is_off(&all(false, 0), CAD));
    }

    #[test]
    fn the_script_gets_groups_by_number() {
        let c: Cloud = serde_json::from_value(json!({ "tong": 2,
            "diem": [{ "id": "a", "ten": "A", "nhom": "Tròn", "noi": "SPCC" }, { "id": "b", "ten": "B", "nhom": null }],
            "canh": [{ "a": 0, "b": 1, "loai": "don" }], "nhom": [{ "ten": "Tròn", "so": 1 }] }))
        .unwrap();
        let d = drawn(&c);
        assert_eq!(
            (&d["diem"][0]["g"], &d["diem"][1]["g"]),
            (&json!(0), &json!(-1))
        );
        assert_eq!(d["nhom"], json!(["Tròn"]));
        assert_eq!(d["mau"], json!(["--kd-g0"]));
        // A kind of work keeps its own colour; the store of before does not say what groups go by.
        let work = Cloud {
            nhom_theo: "gia_cong".into(),
            ..c.clone()
        };
        assert_eq!(
            (dye(&work, 17), dye(&c, 16)),
            ("--kd-p17".into(), "--text-muted".into())
        );
    }

    #[test]
    fn numbers_of_a_drawing_are_written_as_words() {
        assert_eq!(words_of(&json!([5, 8.5])), "5; 8,5");
        assert_eq!(words_of(&json!([{ "d": 5, "so": 2 }])), "d 5, so 2");
        assert_eq!(words_of(&Value::Null), "");
    }
}
