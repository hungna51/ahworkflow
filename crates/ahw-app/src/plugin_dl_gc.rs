//! G21 article 36: the plates whose kind of work the store could not tell. A person marks one or more and says
//! it; the same is done on the record of a plate that was told wrong.

use std::collections::BTreeSet;
use std::sync::Arc;

use ahw_core::plugin_kho_dl::{
    Record, Sheet, UNCLEAR, Unclear, UnclearPlate, VECTOR, WORK_KINDS, Work, ask, got, measure,
};
use ahw_core::plugin_kho_du::ORDERS;
use dioxus::prelude::*;
use serde_json::{Map, Value, json};

use crate::plugin_dl::Part;
use crate::plugin_dl_vec::thumb;
use crate::plugin_kho::{BTN, MAIN, NOTE, SMALL};
use crate::plugin_kho_muc::thousands;
use crate::strings::t;

/// Plates in the list at a time, and the most the store sends at once.
const STEP: u64 = 100;
const MOST: u64 = 500;
/// The choice after the kinds: the plate is only cut.
const ONLY_CUT: usize = WORK_KINDS.len();
/// The longest side of a drawn page, in pixels: the measures of an A3 sheet can be read.
const SIDE: u32 = 2600;
/// How wide the enlarged page is, in percent of the window.
const ZOOM: [u32; 5] = [100, 150, 200, 300, 400];

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Choosing {
    /// The marked plates, by the ID of their record. One that is not in the list any more counts for nothing.
    marked: Signal<BTreeSet<String>>,
    kinds: Signal<BTreeSet<usize>>,
    many: Signal<u64>,
    /// The record whose kind is being changed.
    edit: Signal<Option<String>>,
}

impl Choosing {
    pub fn hook() -> Choosing {
        Choosing {
            marked: use_signal(BTreeSet::new),
            kinds: use_signal(BTreeSet::new),
            many: use_signal(|| STEP),
            edit: use_signal(|| None),
        }
    }

    pub fn many(self) -> u64 {
        (self.many)()
    }

    pub fn forget(&mut self) {
        self.many.set(STEP);
        self.marked.write().clear();
        self.stop();
    }

    /// Nothing is chosen or being changed.
    pub fn stop(&mut self) {
        self.kinds.write().clear();
        self.edit.set(None);
    }

    fn mark(&mut self, ids: &[String], on: bool) {
        let mut all = self.marked.write();
        for id in ids {
            if on {
                all.insert(id.clone());
            } else {
                all.remove(id);
            }
        }
    }

    fn press(&mut self, i: usize) {
        let mut all = self.kinds.write();
        if all.remove(&i) {
            return;
        }
        if i == ONLY_CUT {
            all.clear();
        } else {
            all.remove(&ONLY_CUT);
        }
        all.insert(i);
    }
}

/// The change for these plates: order and name of each.
fn change(plates: &[(Value, String)], kinds: &BTreeSet<usize>) -> Value {
    let plates: Vec<Value> = (plates.iter())
        .map(|(id, name)| json!({ "id": id, "ten_tam": name }))
        .collect();
    let kinds: Vec<&str> = kinds
        .iter()
        .filter_map(|i| WORK_KINDS.get(*i).copied())
        .collect();
    json!({ "hanh_dong": "gia-cong", "tam": plates, "loai": kinds })
}

/// The kinds to press, more than one when a plate has more.
fn kind_buttons(mut state: Choosing, disabled: bool) -> Element {
    let on = state.kinds.read().clone();
    let names = WORK_KINDS.into_iter().chain([t("dl.gc_cut")]);
    rsx! {
        for (i, name) in names.enumerate() {
            button {
                key: "{i}",
                class: BTN,
                r#type: "button",
                "data-role": "dl-loai-{i}",
                "aria-pressed": on.contains(&i).to_string(),
                disabled,
                onclick: move |_| state.press(i),
                {name}
            }
        }
    }
}

/// The list, and below it the kinds to choose from.
#[component]
pub(crate) fn UnclearList(
    list: Unclear,
    /// The plate on the right.
    seen: Option<String>,
    pick: Callback<String>,
    state: Choosing,
    part: Part,
) -> Element {
    let mut state = state;
    let done = part.talk.done;
    use_effect(move || {
        if done.read().is_some() {
            state.stop();
        }
    });
    let data = part.talk.data.read();
    let busy = part.disabled || !part.talk.settled;
    if list.tam.is_empty() {
        return rsx! { p { class: "kd-trong", role: "status", {t("dl.gc_empty")} } };
    }
    let marked: Vec<(Value, String)> = {
        let on = state.marked.read();
        (list.tam.iter().filter(|p| on.contains(&p.id)))
            .map(|p| (p.id_don.clone(), p.ten_tam.clone()))
            .collect()
    };
    let count = marked.len();
    let shown = list.tam.len() as u64;
    let ready = count > 0 && !state.kinds.read().is_empty() && !busy;
    rsx! {
        p { class: "shrink-0 text-[var(--text-muted)]", {t("dl.gc_about")} }
        div { class: "kd-bang kd-cuon", "data-role": "dl-chua-ro",
            for order in list.tam.chunk_by(|a, b| a.id_don == b.id_don) {
                {order_rows(&data, order, seen.as_ref(), pick, state)}
            }
            if shown < list.tong {
                div { class: "flex items-center gap-3 border-t border-[var(--border-c)] p-3",
                    if shown < MOST {
                        button { class: SMALL, r#type: "button", "data-role": "dl-chua-ro-them", disabled: busy, onclick: move |_| state.many += STEP, {t("dl.more")} }
                    }
                    span { class: NOTE, "{thousands(shown)} / {thousands(list.tong)} " {t("dl.gc_plates")} }
                }
            }
        }
        div { class: "kd-gc", role: "group", "aria-label": t("dl.gc_which"),
            b { role: "status",
                if count > 0 { {t("dl.gc_marked")} " {count} " {t("dl.gc_plates")} ". " {t("dl.gc_which")} } else { {t("dl.gc_none")} }
            }
            div { class: "flex flex-wrap items-center gap-2",
                {kind_buttons(state, busy)}
                button {
                    class: format!("{MAIN} ml-auto"),
                    r#type: "button",
                    "data-role": "dl-xac-nhan-loai",
                    disabled: !ready,
                    onclick: move |_| part.talk.act.call((ORDERS, change(&marked, &state.kinds.read()))),
                    {t("dl.gc_confirm")}
                    if count > 0 { " {count} " {t("dl.gc_plates")} }
                }
            }
        }
    }
}

/// The plates of one order, with a box that marks them all.
fn order_rows(
    data: &Map<String, Value>,
    plates: &[UnclearPlate],
    seen: Option<&String>,
    pick: Callback<String>,
    mut state: Choosing,
) -> Element {
    let Some(first) = plates.first() else {
        return rsx! {};
    };
    let on = state.marked.read().clone();
    let all: Vec<String> = plates.iter().map(|p| p.id.clone()).collect();
    let every = all.iter().all(|id| on.contains(id));
    rsx! {
        label { class: "kd-gc-don",
            input {
                r#type: "checkbox",
                checked: every,
                onchange: move |e| state.mark(&all, e.checked()),
            }
            b { {first.ma.clone()} }
            span { class: NOTE, {first.khach.clone()} " · {plates.len()} " {t("dl.gc_plates")} }
        }
        for p in plates {
            div { key: "{p.id}", class: "kd-gc-tam", "aria-current": (seen == Some(&p.id)).then_some("true"),
                input {
                    r#type: "checkbox",
                    "aria-label": "{t(\"dl.gc_mark\")} {p.ten_tam}",
                    "data-role": "dl-chon-{p.ten_tam}",
                    checked: on.contains(&p.id),
                    onchange: {
                        let id = p.id.clone();
                        move |e: FormEvent| state.mark(std::slice::from_ref(&id), e.checked())
                    },
                }
                button {
                    r#type: "button",
                    onclick: {
                        let id = p.id.clone();
                        move |_| pick.call(id.clone())
                    },
                    {thumb(data, &picture_of(p))}
                    span { class: "min-w-0",
                        b { class: "block break-words", {p.ten_tam.clone()} }
                        span { class: "block text-[var(--text-muted)]", {about(p)} }
                        span { class: "block text-[var(--text-muted)]", {p.vi_sao.clone()} }
                    }
                }
            }
        }
    }
}

fn about(p: &UnclearPlate) -> String {
    let thick = measure(&p.do_day);
    let thick = (!thick.is_empty()).then(|| format!("{} {thick}", t("dl.gc_thick")));
    let all = [Some(p.vat_lieu.clone()).filter(|m| !m.is_empty()), thick];
    all.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// As much of a record as its small picture needs.
fn picture_of(p: &UnclearPlate) -> Record {
    Record {
        id: p.id.clone(),
        ten: p.ten_tam.clone(),
        anh: p.anh,
        ..Record::default()
    }
}

/// On the record of a plate: what is done to it, how that is known, and a way to put it right.
#[component]
pub(crate) fn WorkBox(
    work: Work,
    id: String,
    order: Value,
    name: String,
    /// The list beside it asks the same.
    asked: bool,
    state: Choosing,
    part: Part,
) -> Element {
    let mut state = state;
    let busy = part.disabled || !part.talk.settled;
    let editing = !asked && state.edit.read().as_ref() == Some(&id);
    let kinds = match &work.chua_ro {
        Some(_) => UNCLEAR.to_owned(),
        None if work.loai.is_empty() => t("dl.gc_cut").to_owned(),
        None => work.loai.join(", "),
    };
    let (how, words) = match &work.chua_ro {
        Some(why) => ("dl.gc_why", why.clone()),
        None => ("dl.gc_by", work.vi.clone()),
    };
    rsx! {
        dl { class: "kd-dl", "data-role": "dl-gia-cong",
            dt { {t("dl.by_work")} }
            dd { class: "flex flex-wrap items-center gap-2",
                b { class: if work.chua_ro.is_some() { "text-[var(--warn)]" }, {kinds} }
                if !asked && !editing {
                    button {
                        class: SMALL,
                        r#type: "button",
                        "data-role": "dl-sua-loai",
                        disabled: busy,
                        onclick: {
                            let now: BTreeSet<usize> = (WORK_KINDS.iter().enumerate())
                                .filter(|(_, k)| work.loai.iter().any(|l| l == *k))
                                .map(|(i, _)| i)
                                .collect();
                            move |_| {
                                state.kinds.set(now.clone());
                                state.edit.set(Some(id.clone()));
                            }
                        },
                        {t("dl.gc_change")}
                    }
                }
            }
            if !words.is_empty() {
                dt { {t(how)} }
                dd { {words} }
            }
        }
        if editing {
            div { class: "kd-gc mt-2", role: "group", "aria-label": t("dl.gc_which"),
                div { class: "flex flex-wrap gap-2", {kind_buttons(state, busy)} }
                div { class: "flex flex-wrap gap-2",
                    button {
                        class: MAIN,
                        r#type: "button",
                        "data-role": "dl-luu-loai",
                        disabled: busy || state.kinds.read().is_empty(),
                        onclick: move |_| {
                            let what = change(&[(order.clone(), name.clone())], &state.kinds.read());
                            state.stop();
                            part.talk.act.call((ORDERS, what));
                        },
                        {t("dl.gc_save")}
                    }
                    button { class: BTN, r#type: "button", onclick: move |_| state.stop(), {t("kho.cancel")} }
                }
            }
        }
    }
}

/// The page drawn, or why it was not.
async fn drawn(b64: String) -> Result<Arc<str>, String> {
    let work = move || {
        let pdf = ahw_core::order_chat::unbase64(&b64).ok_or("PDF gửi về bị hỏng")?;
        let png = ahw_core::assistant::picture::page(&pdf, 1, SIDE)?;
        Ok(Arc::from(format!(
            "data:image/png;base64,{}",
            ahw_core::files::base64(&png)
        )))
    };
    (tokio::task::spawn_blocking(work).await).unwrap_or_else(|e| Err(e.to_string()))
}

/// The question for the page of our PDF that this record is on.
pub(crate) fn sheet(id: &str) -> Value {
    ask(VECTOR, json!({ "hanh_dong": "trien-khai", "id": id }))
}

/// The page of our own PDF: the views, the flat shape and the measures tell the work on a plate.
#[component]
pub(crate) fn SheetBox(id: String, part: Part) -> Element {
    let mut big = use_signal(|| false);
    let answer = got::<Sheet>(&part.talk.data.read(), &sheet(&id));
    let missing = match &answer {
        Some(s) => s.b64.is_empty(),
        None => part.talk.settled,
    };
    let b64 = answer.map(|s| s.b64).filter(|b| !b.is_empty());
    let picture = use_resource(use_reactive!(|b64| async move {
        match b64 {
            Some(b64) => Some(drawn(b64).await),
            None => None,
        }
    }));
    let drawn = picture.read().clone().flatten();
    rsx! {
        section { class: "kd-gc-goc", "data-role": "dl-trien-khai",
            h4 { class: "font-semibold", {t("dl.gc_sheet")} }
            match drawn {
                _ if missing => rsx! { p { class: "text-[var(--text-muted)]", role: "status", {t("dl.gc_no_sheet")} } },
                Some(Ok(url)) => rsx! {
                    button {
                        class: "kd-gc-to",
                        r#type: "button",
                        "data-role": "dl-phong-to",
                        "aria-label": t("dl.gc_zoom"),
                        title: t("dl.gc_zoom"),
                        onclick: move |_| big.set(true),
                        img { src: "{url}", alt: t("dl.gc_sheet") }
                    }
                    if big() {
                        Enlarged { url: url.clone(), close: move |()| big.set(false) }
                    }
                },
                Some(Err(why)) => rsx! { p { class: "text-[var(--err)]", role: "alert", {t("dl.gc_not_drawn")} " {why}" } },
                None => rsx! { p { class: "kd-trong", role: "status", {t("plugintab.loading")} } },
            }
        }
    }
}

/// The page over the whole screen of the store: larger and smaller, and scrolled.
#[component]
fn Enlarged(url: Arc<str>, close: Callback<()>) -> Element {
    let mut zoom = use_signal(|| 0usize);
    let mut step = move |up: bool| {
        let now = zoom();
        zoom.set(if up {
            (now + 1).min(ZOOM.len() - 1)
        } else {
            now.saturating_sub(1)
        });
    };
    rsx! {
        div {
            class: "kd-gc-lon",
            role: "dialog",
            "aria-modal": "true",
            "aria-label": t("dl.gc_sheet"),
            "data-role": "dl-to",
            tabindex: "-1",
            onkeydown: move |e: KeyboardEvent| {
                e.stop_propagation();
                match e.key() {
                    Key::Escape => close.call(()),
                    Key::Character(c) if c == "+" || c == "=" => step(true),
                    Key::Character(c) if c == "-" => step(false),
                    _ => {}
                }
            },
            div { class: "flex shrink-0 items-center gap-2",
                button { class: BTN, r#type: "button", "data-role": "dl-to-nho", "aria-label": t("dl.zoom_out"), disabled: zoom() == 0, onclick: move |_| step(false), "−" }
                span { class: "w-12 text-center tabular-nums", role: "status", "{ZOOM[zoom()]}%" }
                button { class: BTN, r#type: "button", "data-role": "dl-to-them", "aria-label": t("dl.zoom_in"), disabled: zoom() + 1 == ZOOM.len(), onclick: move |_| step(true), "+" }
                button {
                    class: format!("{MAIN} ml-auto"),
                    r#type: "button",
                    "data-role": "dl-to-dong",
                    onmounted: |e| async move { let _ = e.set_focus(true).await; },
                    onclick: move |_| close.call(()),
                    {t("assistant.picture_close")}
                }
            }
            div { class: "kd-gc-cuon", tabindex: "0",
                img { src: "{url}", alt: t("dl.gc_sheet"), style: "width:{ZOOM[zoom()]}%" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_that_is_only_cut_has_no_kind() {
        let one = [(json!(1), "T-1".to_owned())];
        let of = |kinds: &[usize]| change(&one, &kinds.iter().copied().collect())["loai"].clone();
        assert_eq!(of(&[6, 0]), json!(["Cuộn", "Tarô"]));
        assert_eq!(of(&[ONLY_CUT]), json!([]));
    }
}
