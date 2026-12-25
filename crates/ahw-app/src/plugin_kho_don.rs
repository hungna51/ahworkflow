//! G18h: the finished orders of the knowledge store: the list, the search in every chat, and one
//! order with its plates, files and chat.

use ahw_core::format::Display;
use ahw_core::order_window::safe_to_open;
use ahw_core::plugin_kho::Kho;
use ahw_core::plugin_kho_du::{
    Detail, Hits, ORDERS, Orders, PAGE, PictureState, answer, by_part, order_args, query, summary,
    text,
};
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::plugin_kho::{BOX, BTN, CARD, LABEL, MINOR, NOTE, SMALL, focus, focus_row};
use crate::plugin_kho_bang::{Note, Pager, toast, use_settled_text, use_talk, when};
use crate::plugin_kho_bc::{Desk, trace};
use crate::plugin_kho_cap::IdButton;
use crate::plugin_tab::Run;
use crate::strings::t;

/// Opens a file of an order with the default program; says why when it does not.
pub(crate) fn open_file(path: Option<String>, mut said: Signal<Option<String>>) {
    let why = match path {
        None => Some(t("kho.file_gone").to_owned()),
        Some(p) if !safe_to_open(&p) => Some(format!("{} {p}", t("kho.file_unsafe"))),
        Some(p) if !std::path::Path::new(&p).is_file() => {
            Some(format!("{} {p}", t("kho.file_gone")))
        }
        Some(p) => {
            crate::order_window::open_path(&p);
            None
        }
    };
    said.set(why);
}

#[component]
pub fn KhoOrders(
    kho: Option<Kho>,
    rev: u32,
    disabled: bool,
    display: Display,
    run: EventHandler<Run>,
    on_made: Option<Callback<()>>,
    /// What the searches start with: that of the orders, and that of the chats.
    #[props(default)]
    start: [String; 2],
    /// Its heading.
    children: Element,
) -> Element {
    let [first, said] = start;
    let mut box_text = use_signal(|| first.clone());
    let mut find = use_signal(|| first);
    let mut chat_text = use_signal(|| said.clone());
    let mut chat = use_signal(|| said);
    let mut look = use_signal(|| false);
    let mut from = use_signal(|| 0u64);
    let mut open: Signal<Option<Value>> = use_signal(|| None);
    // The order a repeated plate is taken from, while its id is being asked.
    let mut origin: Signal<Option<String>> = use_signal(|| None);
    let mut file_said: Signal<Option<String>> = use_signal(|| None);
    let mut wanted = match &*open.read() {
        Some(id) => vec![query(
            "don",
            ORDERS,
            json!({ "hanh_dong": "xem", "id": id }),
        )],
        None => {
            let mut all = vec![query(
                "ds",
                ORDERS,
                order_args(&find.read(), look(), from()),
            )];
            if !chat.read().is_empty() {
                let a = json!({ "hanh_dong": "tim-chat", "tim": *chat.read(), "gioi_han": PAGE });
                all.push(query("chat", ORDERS, a));
            }
            all
        }
    };
    if let Some(code) = origin() {
        wanted.push(query("goc", ORDERS, order_args(&code, false, 0)));
    }
    let made = use_callback(move |()| {
        if let Some(f) = on_made {
            f.call(());
        }
    });
    let mut talk = use_talk(wanted, kho.as_ref(), rev, disabled, run, made);
    use_settled_text(
        box_text,
        use_callback(move |s: String| {
            if *find.peek() != s {
                find.set(s);
                from.set(0);
            }
        }),
    );
    use_settled_text(
        chat_text,
        use_callback(move |s: String| chat.set(s.trim().to_owned())),
    );
    let show = use_callback(move |id: Value| {
        talk.data.write().remove("don");
        file_said.set(None);
        open.set(Some(id));
    });
    let back = use_callback(move |()| {
        talk.refused.set(None);
        match open.take() {
            Some(id) => focus_row(&text(&id)),
            None => focus("#kho-khung"),
        }
    });
    let found = answer::<Orders>(&talk.data.read(), "goc");
    let settled = talk.settled;
    use_effect(use_reactive!(|(found, settled)| {
        let (Some(code), Some(found), true) = (origin.peek().clone(), found, settled) else {
            return;
        };
        origin.set(None);
        talk.data.write().remove("goc");
        match found.don.iter().find(|d| d.ma == code) {
            Some(d) => show.call(d.id.clone()),
            None => file_said.set(Some(format!("{code}: {}", t("kho.order_missing")))),
        }
    }));
    let list = answer::<Orders>(&talk.data.read(), "ds");
    let detail = answer::<Detail>(&talk.data.read(), "don")
        .filter(|d| open.read().as_ref() == Some(&d.don.id));
    let hits = answer::<Hits>(&talk.data.read(), "chat").filter(|_| !chat.read().is_empty());
    rsx! {
        section { class: "flex min-w-0 flex-1 flex-col gap-2.5", role: "tabpanel", "data-role": "kho-don",
            if open.read().is_some() {
                div { class: "flex shrink-0",
                    button { class: BTN, r#type: "button", "data-role": "kho-ve", onclick: move |_| back.call(()), {t("kho.order_back")} }
                }
            } else {
                {children}
                p { class: NOTE, {t("kho.orders_about")} }
                div { class: "flex flex-wrap items-center gap-2",
                    input {
                        class: format!("{BOX} [@container(min-width:860px)]:w-[260px]"),
                        r#type: "search",
                        "data-role": "kho-tim",
                        "aria-label": t("kho.orders_find"),
                        placeholder: t("kho.orders_find"),
                        value: box_text(),
                        oninput: move |e| box_text.set(e.value()),
                    }
                    button {
                        class: format!("{BTN} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                        r#type: "button",
                        "data-role": "kho-can-xem",
                        "aria-pressed": look().to_string(),
                        onclick: move |_| {
                            look.set(!look());
                            from.set(0);
                        },
                        {t("kho.need_look")}
                    }
                    input {
                        class: format!("{BOX} [@container(min-width:860px)]:ml-auto [@container(min-width:860px)]:w-[260px]"),
                        r#type: "search",
                        "data-role": "kho-tim-chat",
                        "aria-label": t("kho.chat_find"),
                        placeholder: t("kho.chat_find"),
                        value: chat_text(),
                        oninput: move |e| chat_text.set(e.value()),
                    }
                }
            }
            div {
                id: "kho-khung",
                class: "min-h-0 flex-1 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                tabindex: "0",
                "aria-label": t("kho.list"),
                "aria-busy": (!talk.settled).to_string(),
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Escape && open.peek().is_some() {
                        e.stop_propagation();
                        back.call(());
                    }
                },
                if (talk.lost)() {
                    Note { words: t("kho.ask_failed"), on_retry: talk.again }
                } else if open.read().is_some() {
                    if let Some(d) = detail {
                        OrderView {
                            detail: d,
                            disabled,
                            display,
                            act: talk.act,
                            on_origin: move |code| origin.set(Some(code)),
                            said: file_said,
                        }
                    } else if talk.settled {
                        Note { words: t("kho.order_failed"), on_retry: talk.again }
                    } else {
                        Note { words: t("plugintab.loading"), loading: true }
                    }
                } else {
                    if let Some(h) = hits {
                        ChatHits { hits: h, display, on_open: show }
                    }
                    match list.clone() {
                        Some(l) if l.don.is_empty() => rsx! {
                            Note { words: t(if look() || !find.read().is_empty() { "kho.orders_no_match" } else { "kho.orders_none" }) }
                        },
                        Some(l) => rsx! { OrderList { orders: l, on_open: show } },
                        None if talk.settled => rsx! { Note { words: t("kho.ask_failed"), on_retry: talk.again } },
                        None => rsx! { Note { words: t("plugintab.loading"), loading: true } },
                    }
                }
            }
            if let Some(l) = list.filter(|_| open.read().is_none()) {
                Pager { from: from(), shown: l.don.len(), total: l.tong, turn: move |to| from.set(to) }
            }
            if let Some(why) = (talk.refused)().or(file_said()) {
                p { class: "shrink-0 break-words text-[var(--err)]", role: "alert", "data-role": "kho-loi", {why} }
            }
        }
        {toast(talk, disabled)}
    }
}

/// The store's sentence for a sheet nobody gave a size yet: not a warning.
const NO_SIZE: &str = "Chưa có số khổ";
pub(crate) const HEAD: &str = "sticky top-0 whitespace-nowrap bg-[var(--surface)] px-3 py-2 text-left text-xs font-semibold text-[var(--text-muted)] shadow-[inset_0_-1px_0_var(--border-c)]";
pub(crate) const TD: &str = "border-t border-[var(--border-c)] px-3 py-1.5 align-top";
const WARN_TAG: &str = "inline-block whitespace-nowrap rounded-md border border-[var(--warn)] px-2 text-xs text-[var(--warn)]";
const OK_TAG: &str = "inline-block whitespace-nowrap rounded-md border border-[var(--ok)] px-2 text-xs text-[var(--ok)]";

#[component]
fn OrderList(orders: Orders, on_open: Callback<Value>) -> Element {
    rsx! {
        table { class: "w-full border-collapse", "data-role": "kho-bang",
            thead {
                tr {
                    th { class: HEAD, scope: "col", {t("kho.c_order")} }
                    th { class: HEAD, scope: "col", {t("kho.c_customer")} }
                    th { class: format!("{HEAD} {MINOR}"), scope: "col", {t("kho.c_done")} }
                    th { class: format!("{HEAD} {MINOR}"), scope: "col", {t("kho.c_plates")} }
                    th { class: HEAD, scope: "col", {t("kho.need_look")} }
                    th { class: format!("{HEAD} {MINOR}"), scope: "col", {t("kho.c_messages")} }
                }
            }
            tbody {
                for o in orders.don {
                    tr {
                        key: "{text(&o.id)}",
                        class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                        "data-k": text(&o.id),
                        onclick: {
                            let id = o.id.clone();
                            move |_| on_open.call(id.clone())
                        },
                        td { class: TD,
                            button { class: "py-0.5 text-left font-semibold hover:underline", r#type: "button", {o.ma.clone()} }
                            if o.da_chot {
                                span { class: format!("ml-2 {OK_TAG}"), {t("kho.locked")} }
                            }
                            if !o.loi.is_empty() {
                                span { class: format!("ml-2 {WARN_TAG}"), "data-role": "kho-tung-loi", {t("kho.had_errors")} }
                            }
                        }
                        td { class: TD, {o.khach.clone()} }
                        td { class: format!("{TD} {MINOR}"), {o.ngay_hoan_thanh.clone()} }
                        td { class: format!("{TD} {MINOR} tabular-nums"), "{o.so_tam}" }
                        td { class: format!("{TD} tabular-nums"),
                            if o.so_can_xem > 0 {
                                span { class: WARN_TAG, "{o.so_can_xem}" }
                            } else {
                                "0"
                            }
                        }
                        td { class: format!("{TD} {MINOR} tabular-nums"), "{o.so_tin}" }
                    }
                }
            }
        }
    }
}

#[component]
fn ChatHits(hits: Hits, display: Display, on_open: Callback<Value>) -> Element {
    rsx! {
        div { class: "flex flex-col gap-1 border-b border-[var(--border-c)] p-3", "data-role": "kho-tin",
            h3 { class: LABEL, {t("kho.chat_hits")} }
            if hits.tin.is_empty() {
                p { class: NOTE, {t("kho.chat_none")} }
            }
            ul {
                for (i, m) in hits.tin.into_iter().enumerate() {
                    li { key: "{i}", class: "border-t border-[var(--border-c)] first:border-t-0",
                        button {
                            class: "w-full py-1.5 text-left hover:bg-[var(--hover-bg)]",
                            r#type: "button",
                            onclick: {
                                let id = m.id_don.clone();
                                move |_| on_open.call(id.clone())
                            },
                            span { class: "font-semibold", {m.ma.clone()} }
                            span { class: NOTE, " · {when(&m.luc, &display)} · {m.nguoi}" }
                            span { class: "block break-words", {m.chu.clone()} }
                        }
                    }
                }
            }
            if hits.cat_bot {
                p { class: NOTE, role: "status", {t("kho.chat_cut")} }
            }
        }
    }
}

#[component]
pub(crate) fn OrderView(
    detail: Detail,
    disabled: bool,
    display: Display,
    act: Callback<(&'static str, Value)>,
    on_origin: Callback<String>,
    said: Signal<Option<String>>,
    /// The focus stays in the list while a person goes through it.
    #[props(default)]
    quiet: bool,
) -> Element {
    let don = detail.don.clone();
    let locked = don.da_chot;
    let id = don.id.clone();
    // A link to a message of this order leads there; the next order opens at its top.
    let desk = try_use_context::<Desk>();
    let order = text(&id);
    let marked = use_hook(|| {
        let mut message = desk?.message;
        message.take().filter(|m| m.0 == order).map(|m| m.1)
    });
    let size = |x: &Value, y: &Value| {
        let (x, y) = (text(x), text(y));
        if x.is_empty() || y.is_empty() {
            String::new()
        } else {
            format!("{x}×{y}")
        }
    };
    rsx! {
        div { class: "flex flex-col gap-4 p-3",
            div { class: format!("flex flex-wrap items-center gap-2 {CARD}"),
                div { class: "min-w-0 flex-[1_1_220px]",
                    // The order arrives after the click: focus moves when it is on the page.
                    h3 { id: quiet.then_some("kho-ho-so-ten"), class: "break-words text-sm font-semibold", tabindex: "-1", onmounted: move |e| async move { if !quiet { let _ = e.set_focus(true).await; } }, {don.ma.clone()} " " {don.khach.clone()} }
                    p { class: NOTE, {t("kho.c_done")} " {don.ngay_hoan_thanh} · {don.so_tam} " {t("kho.plate_count")} " · {don.so_can_xem} " {t("kho.look_count")} }
                    if !don.ghi_chu.is_empty() {
                        p { class: "whitespace-pre-wrap break-words", "data-role": "kho-ghi-chu", {don.ghi_chu.clone()} }
                    }
                    if !don.chat_thieu.is_empty() {
                        p { class: "break-words text-xs text-[var(--warn)]", {t("kho.chat_lost")} " {don.chat_thieu.join(\", \")}" }
                    }
                }
                IdButton { ma: don.ma_id.clone().unwrap_or_default() }
                if locked {
                    span { class: OK_TAG, {t("kho.locked")} }
                }
                button {
                    class: BTN,
                    r#type: "button",
                    "data-role": "kho-chot",
                    disabled,
                    onclick: {
                        let id = id.clone();
                        move |_| act.call((ORDERS, json!({ "hanh_dong": "chot", "id": id, "chot": !locked })))
                    },
                    {t(if locked { "kho.unlock" } else { "kho.lock" })}
                }
            }
            if !don.loi.is_empty() {
                section { class: "flex flex-col gap-1 rounded-lg border border-[var(--warn)] px-3 py-2", "data-role": "kho-loi-don",
                    h3 { class: LABEL, {t("kho.order_errors")} }
                    ul {
                        for (i, line) in don.loi.iter().enumerate() {
                            li { key: "{i}", class: "break-words", {line.clone()} }
                        }
                    }
                }
            }
            section { class: "flex flex-col gap-1",
                h3 { class: LABEL, {t("kho.order_plates")} }
                if detail.tam.is_empty() {
                    p { class: NOTE, {t("kho.order_plates_none")} }
                } else {
                    div { class: "overflow-x-auto",
                        table { class: "w-full border-collapse", "data-role": "kho-tam",
                            thead {
                                tr {
                                    th { class: HEAD, scope: "col", {t("kho.c_plate")} }
                                    th { class: HEAD, scope: "col", {t("kho.c_material")} }
                                    th { class: format!("{HEAD} {MINOR}"), scope: "col", {t("kho.c_flat")} }
                                    th { class: format!("{HEAD} {MINOR}"), scope: "col", {t("kho.c_work")} }
                                    th { class: HEAD, scope: "col", {t("kho.c_picture")} }
                                }
                            }
                            tbody {
                                for p in detail.tam.clone() {
                                    tr { key: "{p.ten}",
                                        td { class: TD,
                                            span { class: "font-semibold", {p.ten.clone()} }
                                            if !text(&p.so_luong).is_empty() {
                                                span { class: NOTE, " × {text(&p.so_luong)}" }
                                            }
                                            if detail.don.ma_id.is_some() {
                                                div { class: "mt-1", IdButton { ma: format!("D-TAM-{}-{}", text(&detail.don.id), p.ten), short: true } }
                                            }
                                        }
                                        td { class: TD,
                                            {text(&p.vat_lieu)}
                                            if !text(&p.do_day).is_empty() {
                                                " t{text(&p.do_day)}"
                                            }
                                            // Under the material, so a narrow area keeps the warning.
                                            if !text(&p.kho).is_empty() {
                                                p { class: if text(&p.kho) == NO_SIZE { NOTE } else { "text-xs font-semibold text-[var(--warn)]" }, {text(&p.kho)} }
                                            }
                                        }
                                        td { class: format!("{TD} {MINOR}"),
                                            {size(&p.x, &p.y)}

                                        }
                                        td { class: format!("{TD} {MINOR}"),
                                            for (i, s) in p.cong_doan.iter().enumerate() {
                                                p { key: "{i}", title: s.nguon.clone(), {s.words()} }
                                            }
                                        }
                                        td { class: TD,
                                            div { class: "flex flex-col items-start gap-1",
                                                match p.hinh.state() {
                                                    PictureState::Cut => rsx! { span { class: OK_TAG, {t("kho.cut_done")} } },
                                                    PictureState::Seen => rsx! { span { class: OK_TAG, {t("kho.seen")} } },
                                                    PictureState::CutOnly => rsx! { span { class: NOTE, {t("kho.cut_only")} } },
                                                    PictureState::Look(why) => rsx! {
                                                        span { class: WARN_TAG, {t("kho.need_look")} }
                                                        span { class: NOTE, {why} }
                                                        button {
                                                            class: SMALL,
                                                            r#type: "button",
                                                            "data-role": "kho-da-xem",
                                                            "aria-label": "{t(\"kho.seen\")} {p.ten}",
                                                            disabled,
                                                            onclick: {
                                                                let (id, name) = (id.clone(), p.ten.clone());
                                                                move |_| act.call((ORDERS, json!({ "hanh_dong": "da-xem", "id": id, "ten_tam": name })))
                                                            },
                                                            {t("kho.seen")}
                                                        }
                                                    },
                                                    PictureState::From(code) => rsx! {
                                                        button {
                                                            class: SMALL,
                                                            r#type: "button",
                                                            "data-role": "kho-goc",
                                                            onclick: {
                                                                let code = code.clone();
                                                                move |_| on_origin.call(code.clone())
                                                            },
                                                            {t("kho.taken_from")} " {code}"
                                                        }
                                                    },
                                                    PictureState::Other(s) => rsx! { span { class: NOTE, {if s == "lap_lai" { t("kho.repeat_plate").to_owned() } else { s }} } },
                                                }
                                                if !p.hinh.tep.is_empty() {
                                                    button {
                                                        class: SMALL,
                                                        r#type: "button",
                                                        "aria-label": "{t(\"kho.open_picture\")} {p.ten}",
                                                        onclick: {
                                                            let path = detail.picture_path(&p.hinh);
                                                            move |_| open_file(path.clone(), said)
                                                        },
                                                        {t("kho.open_picture")}
                                                    }
                                                }
                                                if p.hinh.state() == PictureState::CutOnly {
                                                    if let Some((name, path)) = detail.cut_drawing() {
                                                        button {
                                                            class: SMALL,
                                                            r#type: "button",
                                                            "data-role": "kho-mo-file-cat",
                                                            "aria-label": "{t(\"kho.open_drawing\")} {name} {p.ten}",
                                                            onclick: move |_| open_file(Some(path.clone()), said),
                                                            {t("kho.open_drawing")} " {name}"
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
                }
            }
            section { class: "flex flex-col gap-2",
                h3 { class: LABEL, {t("kho.order_files")} }
                if detail.tep.is_empty() {
                    p { class: NOTE, {t("kho.order_files_none")} }
                }
                for (heading, files) in by_part(&detail.tep) {
                    div { key: "{heading}",
                        h4 { class: "text-xs font-semibold text-[var(--text-muted)]", {heading.clone()} }
                        div { class: "flex flex-wrap gap-1.5 pt-1",
                            for (i, f) in files.into_iter().enumerate() {
                                button {
                                    key: "{i}",
                                    class: "max-w-full break-all rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-2.5 py-1 text-left hover:bg-[var(--hover-bg)]",
                                    r#type: "button",
                                    "data-role": "kho-tep",
                                    onclick: {
                                        let path = f.duong_dan.clone();
                                        move |_| open_file(Some(path.clone()), said)
                                    },
                                    {f.ten.clone()}
                                }
                            }
                        }
                    }
                }
            }
            section { class: "flex flex-col gap-1",
                h3 { class: LABEL, {t("kho.order_chat")} }
                if detail.chat.is_empty() {
                    p { class: NOTE, {t("kho.order_chat_none")} }
                }
                ul {
                    for (i, m) in detail.chat.iter().enumerate().map(|(i, m)| (m.stt.unwrap_or(i as i64), m)) {
                        li {
                            key: "{i}",
                            id: "kho-tin-{i}",
                            class: if marked == Some(i) { "rounded-md border border-[var(--accent-c)] bg-[var(--hover-bg)] px-2 py-1.5" } else { "border-t border-[var(--border-c)] py-1.5 first:border-t-0" },
                            tabindex: (marked == Some(i)).then_some("-1"),
                            onmounted: move |e| async move {
                                if marked == Some(i) {
                                    let _ = e.set_focus(true).await;
                                }
                            },
                            // Evidence names a message by this number.
                            p { class: NOTE, {t("kho.message_no")} " {i} · {when(&m.luc, &display)} · {m.nguoi}" }
                            p { class: "whitespace-pre-wrap break-words", {m.chu.clone()} }
                            if !summary(&m.tep).is_empty() {
                                p { class: NOTE, {summary(&m.tep)} }
                            }
                        }
                    }
                }
            }
            // Folded: read when someone asks who did what.
            if !detail.lich_su.is_empty() {
                details { "data-role": "kho-lich-su-don",
                    summary { class: format!("cursor-pointer {LABEL}"), {t("kho.order_history")} " ({detail.lich_su.len()})" }
                    ul { class: "pt-1",
                        for (i, e) in detail.lich_su.iter().enumerate() {
                            li { key: "{i}", class: format!("flex flex-col gap-1 border-t border-[var(--border-c)] py-1.5 first:border-t-0 {NOTE}"),
                                "{when(&e.luc, &display)} · {e.may} · {e.viec}"
                                {trace(&e.vet)}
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
    use crate::a11y::assert_controls_named;
    use ahw_core::format::DateFormat;

    const UTC: Display = Display {
        offset_min: 0,
        date: DateFormat::Dmy,
    };

    /// Invented data: one order with one plate of each picture state.
    fn detail() -> Detail {
        let plate = |ten: &str, hinh: Value| json!({ "ten": ten, "vat_lieu": "SUS304", "do_day": 3, "x": 100, "y": 200, "so_luong": 2, "hinh": hinh, "cong_doan": [{ "ten": "Bẻ", "so_luong": 2, "chieu_dai": 500, "nguon": "-data.csv" }], "kho": null });
        serde_json::from_value(json!({
            "don": { "id": 7, "ma": "900001", "khach": "Khách A", "so_tam": 4, "so_can_xem": 1, "da_chot": true, "ghi_chu": "ghi chú thử", "chat_thieu": ["anh.png"], "loi": ["2026-01-02 · Sai thử · Dòng lỗi thử"] },
            "tam": [
                plate("T-1", json!({ "trang_thai": "da_tach", "tep": "T-1.dxf" })),
                plate("T-2", json!({ "trang_thai": "can_xem", "ly_do": "lệch 2 mm" })),
                plate("T-3", json!({ "don_goc": "900000" })),
                plate("T-4", json!({ "trang_thai": "da_xem" }))],
            "tep": [{ "phan": "3-File gốc", "ten": "900001-s.zip", "duong_dan": "" }, { "phan": "1-Bản vẽ khách", "ten": "ve.pdf", "duong_dan": "" }],
            "chat": [{ "luc": "2026-01-02T08:00:00Z", "nguoi": "Người A", "chu": "xin chào", "tep": null }],
            "lich_su": [{ "luc": "2026-01-03T08:00:00Z", "may": "may-01", "viec": "chốt đơn" }]
        }))
        .unwrap()
    }

    #[component]
    fn One() -> Element {
        let act = use_callback(|_: (&'static str, Value)| {});
        let on_origin = use_callback(|_: String| {});
        let said = use_signal(|| None);
        rsx! { OrderView { detail: detail(), disabled: false, display: UTC, act, on_origin, said } }
    }

    #[component]
    fn Listed() -> Element {
        let orders = serde_json::from_value(json!({ "tong": 2, "don": [
            { "id": 1, "ma": "900001", "loi": ["dòng lỗi"] },
            { "id": 2, "ma": "900002", "loi": [] }] }))
        .unwrap();
        rsx! { OrderList { orders, on_open: |_| {} } }
    }

    #[test]
    fn only_an_order_with_errors_is_marked_in_the_list() {
        let mut dom = VirtualDom::new(Listed);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_eq!(h.matches("kho-tung-loi").count(), 1, "{h}");
        assert_controls_named(&h);
    }

    /// Evidence names a message by its number in the store, not by its place among those shown.
    #[test]
    fn a_message_has_the_number_the_store_gives_it() {
        fn app() -> Element {
            let act = use_callback(|_: (&'static str, Value)| {});
            let on_origin = use_callback(|_: String| {});
            let said = use_signal(|| None);
            let mut d = detail();
            let mut later = d.chat[0].clone();
            later.stt = Some(41);
            d.chat.push(later);
            rsx! { OrderView { detail: d, disabled: false, display: UTC, act, on_origin, said } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in ["id=\"kho-tin-0\"", "id=\"kho-tin-41\"", "Tin 41 · "] {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    #[test]
    fn an_order_shows_its_lock_plates_folder_parts_and_chat() {
        let mut dom = VirtualDom::new(One);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for words in [
            "ghi chú thử",
            "anh.png",
            "Đã xem",
            "Đã chốt",
            "Mở chốt",
            "Đã tách",
            "lệch 2 mm",
            "kho-da-xem",
            "Lấy từ đơn 900000",
            "Bẻ × 2 · 500 mm",
            "xin chào",
            "Dòng lỗi thử",
            "<details",
            "chốt đơn",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        let at = |s: &str| h.find(s).unwrap();
        assert!(at("Dòng lỗi thử") < at("data-role=\"kho-tam\""), "{h}");
        assert!(at("1-Bản vẽ khách") < at("3-File gốc"), "{h}");
        assert_controls_named(&h);
    }
}
