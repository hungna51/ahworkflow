//! The customers' drawings by company, name and order, in the tab "Kho dữ liệu". A PDF is the drawing to
//! work from; a CAD file only comes with it.

use std::sync::Arc;

use ahw_core::plugin_kho_dl::{
    DRAWINGS, Drawing, Drawings, Map as Cloud, Picture, Version, WholeDrawing, ask, got,
};
use ahw_core::plugin_kho_du::PAGE;
use dioxus::prelude::*;
use serde_json::{Map, Value, json};

use crate::plugin_dl::{BLUE, Part, To, WARN, branch, pill, use_last};
use crate::plugin_dl_vec::{Points, next_pictures, picture};
use crate::plugin_kho::{BOX, BTN, MAIN, NOTE, SMALL};
use crate::plugin_kho_bang::{Note, Pager, use_settled_text};
use crate::plugin_kho_don::{HEAD, PLAIN_TAG, TD, WARN_TAG, open_file, when_day};
use crate::plugin_kho_muc::thousands;
use crate::strings::t;

/// Pages shown of one file.
const PAGES: usize = 4;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Names {
    typed: Signal<String>,
    find: Signal<String>,
    /// `Some("")`: the files without a company.
    firm: Signal<Option<String>>,
    /// Only the files without a name.
    unclear: Signal<bool>,
    map: Signal<bool>,
    flat: Signal<bool>,
    from: Signal<u64>,
    /// `None`: the first one.
    pick: Signal<Option<String>>,
    /// The file whose name is being written, by `Version::file_id`.
    edit: Signal<Option<String>>,
    said: Signal<Option<String>>,
}

/// The first page of everything: the tree counts by it.
fn all() -> Value {
    ask(
        DRAWINGS,
        json!({ "hanh_dong": "ds", "tim": "", "chua_ro": false, "tu": 0, "gioi_han": PAGE }),
    )
}

fn whole(id: &str) -> Value {
    ask(DRAWINGS, json!({ "hanh_dong": "xem", "id": id }))
}

impl Names {
    pub fn hook() -> Names {
        let mut s = Names {
            typed: use_signal(String::new),
            find: use_signal(String::new),
            firm: use_signal(|| None),
            unclear: use_signal(|| false),
            map: use_signal(|| false),
            flat: use_signal(|| false),
            from: use_signal(|| 0),
            pick: use_signal(|| None),
            edit: use_signal(|| None),
            said: use_signal(|| None),
        };
        use_settled_text(
            s.typed,
            use_callback(move |now: String| {
                if *s.find.peek() != now {
                    s.find.set(now);
                    s.forget();
                }
            }),
        );
        s
    }

    fn forget(&mut self) {
        self.from.set(0);
        self.choose(None);
    }

    fn choose(&mut self, id: Option<String>) {
        self.pick.set(id);
        self.edit.set(None);
        self.said.set(None);
    }

    fn branch(&mut self, firm: Option<String>, unclear: bool) {
        self.firm.set(firm);
        self.unclear.set(unclear);
        if unclear {
            self.map.set(false);
        }
        self.forget();
    }

    /// The drawing on the right stays, but a file without a name is not on the map.
    fn see(&mut self, map: bool, on: Option<String>) {
        if (self.unclear)() && map {
            self.branch(None, false);
        } else {
            self.pick.set(on);
        }
        self.map.set(map);
    }

    fn args(self, action: &str) -> Value {
        let mut a = json!({ "hanh_dong": action, "tim": self.find.read().trim() });
        if let Some(firm) = &*self.firm.read() {
            a["khach"] = firm.as_str().into();
        }
        a
    }

    fn list(self) -> Value {
        let mut a = self.args("ds");
        a["chua_ro"] = (self.unclear)().into();
        a["tu"] = (self.from)().into();
        a["gioi_han"] = PAGE.into();
        ask(DRAWINGS, a)
    }

    fn points(self) -> Value {
        ask(DRAWINGS, self.args("so-do"))
    }

    /// The drawing on the right: the chosen one, else the first on the screen.
    fn id(self, data: &Map<String, Value>) -> Option<String> {
        if let Some(id) = (self.pick)() {
            return Some(id);
        }
        if (self.map)() {
            return Some(got::<Cloud>(data, &self.points())?.diem.first()?.id.clone());
        }
        Some(
            (got::<Drawings>(data, &self.list())?.ban_ve.first()?)
                .id
                .clone(),
        )
    }

    /// How many drawings have a name; `None` until they were asked for.
    pub fn count(self, data: &Map<String, Value>) -> Option<u64> {
        got::<Drawings>(data, &all()).map(|d| d.dem.tong_ten)
    }

    pub fn wanted(self, data: &Map<String, Value>) -> Vec<Value> {
        let shown = if (self.map)() {
            self.points()
        } else {
            self.list()
        };
        let mut every = vec![all()];
        if shown != every[0] {
            every.push(shown);
        }
        if let Some(q) = self.id(data).map(|id| whole(&id)) {
            let pages: Vec<String> = (got::<WholeDrawing>(data, &q).iter())
                .flat_map(|w| w.ban.iter().rev())
                .flat_map(|v| v.trang.iter().take(PAGES).cloned())
                .collect();
            every.push(q);
            every.extend(next_pictures(&pages, data));
        }
        every
    }
}

fn firm_name(firm: &str) -> String {
    if firm.is_empty() {
        t("dl.n_no_firm").to_owned()
    } else {
        firm.to_owned()
    }
}

/// The companies with their drawings, under the collections.
pub(crate) fn firms(mut state: Names, data: &Map<String, Value>) -> Element {
    let Some(d) = got::<Drawings>(data, &all()) else {
        return rsx! {};
    };
    let (firm, unclear) = ((state.firm)(), (state.unclear)());
    rsx! {
        div { class: "kd-cty", "data-role": "dl-cong-ty-ban-ve",
            h4 { class: "kd-nhom", {t("kho.c_company")} }
            {branch(BLUE, t("dl.n_all_firms"), Some(d.dem.tong_ten), firm.is_none() && !unclear, None, None, Callback::new(move |()| state.branch(None, false)))}
            {branch(WARN, t("dl.n_unclear"), Some(d.dem.chua_ro), unclear, None, None, Callback::new(move |()| state.branch(None, true)))}
            for f in d.cong_ty {
                {firm_branch(state, f.ten.unwrap_or_default(), f.so)}
            }
        }
    }
}

fn firm_branch(mut state: Names, name: String, count: u64) -> Element {
    let on = !(state.unclear)() && state.firm.read().as_ref() == Some(&name);
    let words = firm_name(&name);
    let pick = Callback::new(move |()| state.branch(Some(name.clone()), false));
    branch(BLUE, &words, Some(count), on, None, None, pick)
}

/// What stands to the right of the collections: the drawings and the chosen one.
#[component]
pub(crate) fn NamesView(state: Names, part: Part) -> Element {
    let mut state = state;
    let settled = part.talk.settled;
    let data = part.talk.data.read();
    let map = (state.map)();
    let list = got::<Drawings>(&data, &state.list());
    let cloud = use_last(got::<Cloud>(&data, &state.points()));
    let id = state.id(&data);
    let chosen = (id.as_ref()).and_then(|id| got::<WholeDrawing>(&data, &whole(id)));
    // A file asked for by its place is on the list under the name of its drawing.
    let on = chosen.as_ref().map(|w| w.ban_ve.id.clone()).or(id);
    let pick = use_callback(move |id: String| state.choose(Some(id)));
    let waiting = || match settled {
        true => rsx! { Note { words: t("kho.ask_failed"), on_retry: part.talk.again } },
        false => rsx! { Note { words: t("plugintab.loading"), loading: true } },
    };
    let nothing = || rsx! { p { class: "kd-trong", {t("dl.n_none")} } };
    let shown = on.clone();
    let see = use_callback(move |map: bool| state.see(map, shown.clone()));
    rsx! {
        div { class: "kd-giua",
            div { class: "flex shrink-0 flex-wrap items-center gap-2",
                div { class: "min-w-0 flex-[1_1_180px]",
                    input {
                        class: BOX,
                        r#type: "search",
                        "data-role": "dl-tim-ban-ve",
                        "aria-label": t("dl.n_find"),
                        placeholder: t("dl.n_hint"),
                        value: (state.typed)(),
                        oninput: move |e| state.typed.set(e.value()),
                    }
                }
                div { class: "kd-phan", role: "group", "aria-label": t("dl.how_to_see"),
                    {pill("dl.n_list", !map, Callback::new(move |()| see.call(false)))}
                    {pill("dl.v_points", map, Callback::new(move |()| see.call(true)))}
                }
            }
            if map {
                match cloud {
                    Some(c) if c.diem.is_empty() => nothing(),
                    Some(c) => {
                        let (total, drawn) = (c.tong, c.diem.len());
                        rsx! {
                            div { class: "kd-cg shrink-0",
                                span { i { style: "--c: var(--kt-c3)" } {t("kho.c_company")} }
                                span { i { style: "--c: var(--text-muted)" } {t("dl.n_dot")} }
                                span { i { class: "kd-vach" } {t("dl.n_line")} }
                            }
                            Points {
                                cloud: Arc::new(c),
                                flat: state.flat,
                                full: false,
                                look: json!({ "id": on, "hub": null, "color": false, "off": [] }),
                                pick,
                                hub: Callback::new(move |h| state.branch(Some(h), false)),
                            }
                            p { class: "shrink-0 tabular-nums text-[var(--text-muted)]", "data-role": "dl-so-ban-ve",
                                "{thousands(total)} " {t("dl.n_word")}
                                if total > drawn as u64 {
                                    ", " {t("dl.drawn")} " {drawn}"
                                }
                            }
                        }
                    }
                    None => waiting(),
                }
            } else {
                match list {
                    Some(l) if l.ban_ve.is_empty() => nothing(),
                    Some(l) => rsx! {
                        {rows(&l.ban_ve, on.as_ref(), pick)}
                        Pager { from: (state.from)(), shown: l.ban_ve.len(), total: l.tong, turn: move |n| { state.from.set(n); state.choose(None); } }
                    },
                    None => waiting(),
                }
            }
        }
        aside { class: "kd-ben kd-ben-rong", "aria-label": t("dl.n_name"), "data-role": "dl-ban-ve",
            if let Some(w) = chosen {
                {detail(&data, &w, state, part, pick)}
            } else if on.is_some() {
                {waiting()}
            }
        }
    }
}

fn rows(all: &[Drawing], on: Option<&String>, pick: Callback<String>) -> Element {
    rsx! {
        div { class: "kd-bang kd-cuon",
            table { class: "w-full border-collapse", "data-role": "dl-ds-ban-ve",
                thead {
                    tr {
                        for name in ["dl.n_name", "kho.c_company", "dl.n_orders", "dl.n_newest", "dl.n_files"] {
                            th { class: HEAD, scope: "col", {t(name)} }
                        }
                    }
                }
                tbody {
                    for d in all {
                        tr {
                            key: "{d.id}",
                            class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                            "aria-current": (on == Some(&d.id)).then_some("true"),
                            onclick: {
                                let id = d.id.clone();
                                move |_| pick.call(id.clone())
                            },
                            td { class: TD,
                                button { class: "kt-lien break-words text-left", r#type: "button", {d.name().to_owned()} }
                                if d.ten.is_none() {
                                    " " span { class: WARN_TAG, {t("dl.n_unclear")} }
                                }
                            }
                            td { class: TD, {firm_name(&d.khach)} }
                            td { class: format!("{TD} tabular-nums"), "{d.so_don}" }
                            td { class: format!("{TD} whitespace-nowrap"),
                                if let Some(o) = d.don.first() {
                                    {o.ma.clone()}
                                    div { class: NOTE, {when_day(&o.ngay)} }
                                }
                            }
                            td { class: format!("{TD} whitespace-nowrap"), {kinds(d)} }
                        }
                    }
                }
            }
        }
    }
}

fn kinds(d: &Drawing) -> String {
    let all: Vec<&str> = [("PDF", d.pdf), ("CAD", d.cad)]
        .into_iter()
        .filter_map(|(name, has)| has.then_some(name))
        .collect();
    format!("{} ({})", all.join(", "), d.so_tep)
}

fn detail(
    data: &Map<String, Value>,
    w: &WholeDrawing,
    state: Names,
    part: Part,
    pick: Callback<String>,
) -> Element {
    let d = &w.ban_ve;
    let away =
        (w.ban.iter().flat_map(|v| &v.don)).all(|o| !std::path::Path::new(&o.duong_dan).is_file());
    rsx! {
        h3 { class: "break-words text-[17px] font-semibold", {d.name().to_owned()} }
        p { class: "text-[var(--text-muted)]",
            {firm_name(&d.khach)}
            if d.ten.is_none() {
                " · " {t("dl.n_unclear")}
            }
        }
        if d.cong_trinh {
            p { class: NOTE, {t("dl.n_site")} }
        }
        h4 { class: "mt-3 font-semibold", {t("dl.n_orders")} " ({d.so_don})" }
        div { class: "mt-1 flex flex-wrap gap-1.5", "data-role": "dl-don-ban-ve",
            for o in d.don.iter() {
                button {
                    key: "{o.id}",
                    class: SMALL,
                    r#type: "button",
                    title: when_day(&o.ngay),
                    onclick: {
                        let id = o.id.clone();
                        move |_| part.go.call(To::Order(id.clone()))
                    },
                    {o.ma.clone()}
                }
            }
        }
        h4 { class: "mt-4 font-semibold", {t("dl.n_versions")} }
        if away {
            p { class: NOTE, "data-role": "dl-tep-xa", {t("kho.files_away")} }
        }
        if let Some(why) = (state.said)() {
            p { class: "text-[var(--err)]", role: "alert", {why} }
        }
        for v in w.ban.iter().rev() {
            VersionBox { key: "{v.file_id()}", v: v.clone(), pages: pages(data, v), state, part }
        }
        if !w.gan_giong.is_empty() {
            h4 { class: "mt-4 font-semibold", {t("dl.n_near")} }
            p { class: NOTE, {t("dl.n_near_why")} }
            ul { class: "mt-1 grid gap-1", "data-role": "dl-ten-gan",
                for n in w.gan_giong.iter() {
                    li { key: "{n.id}",
                        button {
                            class: "kt-lien break-words text-left",
                            r#type: "button",
                            onclick: {
                                let id = n.id.clone();
                                move |_| pick.call(id.clone())
                            },
                            {n.ten.clone()}
                        }
                        span { class: NOTE, " {n.so_don} " {t("dl.n_orders").to_lowercase()} }
                    }
                }
            }
        }
    }
}

/// The small pictures of a file, each once it has come.
fn pages(data: &Map<String, Value>, v: &Version) -> Vec<Option<String>> {
    (v.trang.iter().take(PAGES))
        .map(|id| {
            got::<Picture>(data, &picture(id))
                .filter(|p| !p.b64.is_empty())
                .map(|p| format!("data:{};base64,{}", p.mime, p.b64))
        })
        .collect()
}

#[component]
fn VersionBox(v: Version, pages: Vec<Option<String>>, state: Names, part: Part) -> Element {
    let mut state = state;
    let mut name = use_signal(String::new);
    let me = v.file_id();
    let editing = state.edit.read().as_ref() == Some(&me);
    let cad = v.loai == "CAD";
    let path = (v.don.iter().map(|o| &o.duong_dan))
        .find(|p| std::path::Path::new(p).is_file())
        .cloned();
    let busy = part.disabled || !part.talk.settled;
    let send = {
        let (order, file) = (v.id_don.clone(), v.tep.clone());
        use_callback(move |ten: String| {
            state.edit.set(None);
            let args =
                json!({ "hanh_dong": "sua-ten", "id_don": order, "tep": file, "ten": ten.trim() });
            part.talk.act.call((DRAWINGS, args));
        })
    };
    rsx! {
        section { class: "kd-ban", "data-role": "dl-phien-ban",
            if !pages.is_empty() {
                div { class: "kd-trang",
                    for (i, src) in pages.into_iter().enumerate() {
                        match src {
                            Some(src) => rsx! { img { key: "{i}", class: "kd-tn", alt: "{v.tep}, {i + 1}", src } },
                            None => rsx! { span { key: "{i}", class: "kd-tn kd-cho", role: "img", "aria-label": "{v.tep}, {i + 1}" } },
                        }
                    }
                }
            }
            div { class: "flex flex-wrap items-center gap-1.5",
                span { class: PLAIN_TAG, {if cad { "CAD" } else { "PDF" }} }
                span { class: PLAIN_TAG, {if v.kieu.is_empty() { t("dl.n_first").to_owned() } else { v.kieu.clone() }} }
                span { class: "text-[var(--text-muted)]", {when_day(&v.ngay)} }
            }
            p { class: "break-words", {v.tep.clone()} }
            p { class: NOTE, {v.don.iter().map(|o| o.ma.as_str()).collect::<Vec<_>>().join(", ")} }
            if !v.nguon.is_empty() {
                p { class: NOTE, {t("dl.n_from")} ": {v.nguon}" }
            }
            if !v.nhac.is_empty() {
                p { class: "text-[var(--warn)]", {v.nhac.clone()} }
            }
            if editing {
                form {
                    class: "grid gap-1.5",
                    onsubmit: move |e| {
                        e.prevent_default();
                        if !name.peek().trim().is_empty() {
                            send.call(name());
                        }
                    },
                    input {
                        class: BOX,
                        "data-role": "dl-ten-moi",
                        "aria-label": t("dl.n_name"),
                        value: name(),
                        oninput: move |e| name.set(e.value()),
                    }
                    p { class: NOTE, {t("dl.n_rename_hint")} }
                    div { class: "flex flex-wrap gap-1.5",
                        button { class: MAIN, r#type: "submit", "data-role": "dl-luu-ten", disabled: busy || name.read().trim().is_empty(), onclick: move |e| { e.prevent_default(); send.call(name()); }, {t("dl.n_save")} }
                        if v.nguoi_sua {
                            button { class: BTN, r#type: "button", disabled: busy, onclick: move |_| send.call(String::new()), {t("dl.n_by_machine")} }
                        }
                        button { class: BTN, r#type: "button", onclick: move |_| state.edit.set(None), {t("kho.cancel")} }
                    }
                }
            } else {
                div { class: "flex flex-wrap gap-1.5",
                    if let Some(p) = path {
                        button { class: SMALL, r#type: "button", "data-role": "dl-mo-tep", onclick: move |_| open_file(Some(p.clone()), state.said), {t(if cad { "dl.n_open_cad" } else { "dl.n_open_pdf" })} }
                    }
                    button {
                        class: SMALL,
                        r#type: "button",
                        "data-role": "dl-sua-ten",
                        "aria-label": "{t(\"dl.n_rename\")} {v.tep}",
                        disabled: busy,
                        onclick: {
                            let now = v.ten.clone();
                            move |_| {
                                name.set(now.clone());
                                // The file keeps its place when its name, so its drawing, changes.
                                state.choose(Some(me.clone()));
                                state.edit.set(Some(me.clone()));
                            }
                        },
                        {t("dl.n_rename")}
                    }
                }
            }
        }
    }
}
